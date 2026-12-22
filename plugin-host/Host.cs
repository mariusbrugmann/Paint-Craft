// Loads paint.net effect plugins and runs them for Paint-Craft, which connects through a Unix socket.
// See ../docs/PLUGINS.md for what is supported.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Linq;
using System.Net.Sockets;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Loader;
using System.Text;
using System.Threading.Tasks;
using PaintDotNet;
using PaintDotNet.Effects;
using PaintDotNet.PropertySystem;

namespace PaintCraft
{
    sealed class Loaded
    {
        public string Name, Group;
        public Type Type;
        public List<Param> Params = new List<Param>();
    }

    sealed class Param
    {
        public object Property;
        public int Part;               // For a pair: 0 is X, and 1 is Y.
        public string Kind, Label;
        public double Min, Max, Default, Scale = 1;
        public string[] Choices = Array.Empty<string>();
    }

    static class Host
    {
        static readonly List<Loaded> Effects = new List<Loaded>();
        static readonly List<string> Errors = new List<string>();
        static readonly Dictionary<string, Assembly> Made = new Dictionary<string, Assembly>();
        const int MaxSide = 65535;

        static int Main(string[] args)
        {
            if (args.Length < 2)
            {
                Console.Error.WriteLine("Usage: PaintCraft.PluginHost PLUGIN-FOLDER SOCKET-OR-PIPE [PARENT-PROCESS]");
                return 2;
            }
            CultureInfo.DefaultThreadCurrentCulture = CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
            if (Directory.Exists(args[0]))
                foreach (var file in Directory.GetFiles(args[0], "*.dll", SearchOption.AllDirectories).OrderBy(f => f, StringComparer.Ordinal))
                    Load(file);
            Console.WriteLine($"{Effects.Count} effects, {Errors.Count} errors");
            foreach (var e in Errors)
                Console.WriteLine("  " + e);
            if (args.Length > 2)
                EndWith(int.Parse(args[2]));
            if (OperatingSystem.IsWindows())
                ServePipe(args[1]);
            else
                ServeSocket(args[1]);
            return 0;
        }

        // Ends this process when the app does, even if the app crashed.
        static void EndWith(int parent)
        {
            System.Diagnostics.Process app;
            try { app = System.Diagnostics.Process.GetProcessById(parent); }
            catch (ArgumentException) { Environment.Exit(0); return; }
            new System.Threading.Thread(() => { app.WaitForExit(); Environment.Exit(0); }) { IsBackground = true }.Start();
        }

        [System.Runtime.Versioning.SupportedOSPlatform("windows")]
        static void ServePipe(string name)
        {
            while (true)
            {
                // Only this user may ask us to run code.
                using var pipe = new NamedPipeServerStream(name, PipeDirection.InOut, 1, PipeTransmissionMode.Byte, PipeOptions.CurrentUserOnly, 1 << 16, 1 << 16);
                try
                {
                    pipe.WaitForConnection();
                    Answer(pipe);
                    // Otherwise closing the pipe would throw away what the app hasn't read yet.
                    pipe.WaitForPipeDrain();
                }
                catch (IOException) { }
            }
        }

        [System.Runtime.Versioning.UnsupportedOSPlatform("windows")]
        static void ServeSocket(string path)
        {
            File.Delete(path);
            using var server = new Socket(AddressFamily.Unix, SocketType.Stream, ProtocolType.Unspecified);
            server.Bind(new UnixDomainSocketEndPoint(path));
            // Only this user may ask us to run code.
            File.SetUnixFileMode(path, UnixFileMode.UserRead | UnixFileMode.UserWrite);
            server.Listen(4);
            while (true)
            {
                using var client = server.Accept();
                try
                {
                    using var s = new NetworkStream(client);
                    Answer(s);
                }
                catch (IOException) { }
                catch (SocketException) { }
            }
        }

        static void Load(string file)
        {
            var name = Path.GetFileName(file);
            try
            {
                // Each plugin gets a context of its own, so that two may bring the same library.
                var context = new AssemblyLoadContext(name);
                context.Resolving += (c, wanted) =>
                {
                    if (!Facades.Covers(wanted.Name))
                    {
                        var beside = Path.Combine(Path.GetDirectoryName(file), wanted.Name + ".dll");
                        return File.Exists(beside) ? c.LoadFromAssemblyPath(beside) : null;
                    }
                    lock (Made)
                    {
                        if (!Made.TryGetValue(wanted.Name, out var a))
                            Made[wanted.Name] = a = AssemblyLoadContext.Default.LoadFromStream(Facades.Make(wanted));
                        return a;
                    }
                };
                var assembly = context.LoadFromAssemblyPath(Path.GetFullPath(file));
                Type[] types;
                try { types = assembly.GetTypes(); }
                catch (ReflectionTypeLoadException e)
                {
                    types = e.Types.Where(t => t != null).ToArray();
                    if (!types.Any(IsEffect))
                        throw e.LoaderExceptions.FirstOrDefault() ?? e;
                }
                foreach (var t in types.Where(IsEffect))
                {
                    try { Effects.Add(Describe(t)); }
                    catch (Exception e) { Errors.Add($"{name}: {t.Name}: {Reason(e)}"); }
                }
            }
            catch (BadImageFormatException) { Errors.Add($"{name}: It isn't a .NET plugin."); }
            catch (Exception e) { Errors.Add($"{name}: {Reason(e)}"); }
        }

        static bool IsEffect(Type t) => typeof(Effect).IsAssignableFrom(t) && !t.IsAbstract && t.GetConstructor(Type.EmptyTypes) != null;

        static string Reason(Exception e)
        {
            while (e is TargetInvocationException || e is TypeInitializationException || e is AggregateException)
            {
                if (e.InnerException == null) break;
                e = e.InnerException;
            }
            var text = e.Message.Replace('\n', ' ').Replace('\t', ' ').Replace('\r', ' ');
            return e is TypeLoadException || e is MissingMemberException || e is FileNotFoundException
                ? "It needs a part of paint.net or Windows that Paint-Craft doesn't have: " + text : text;
        }

        static Loaded Describe(Type t)
        {
            using var effect = (Effect)Activator.CreateInstance(t);
            var l = new Loaded { Name = effect.Name.Replace("\u2026", "").TrimEnd('.', ' '), Group = string.IsNullOrEmpty(effect.SubMenuName) ? "paint.net" : effect.SubMenuName, Type = t };
            if (effect is PropertyBasedEffect p)
            {
                effect.EnvironmentParameters = EffectEnvironmentParameters.Default;
                var all = p.CreatePropertyCollection();
                var ui = p.CreateConfigUI(all);
                foreach (var q in all)
                    AddParams(l.Params, q, ui);
            }
            else if ((effect.Options.Flags & EffectFlags.Configurable) != 0)
                throw new NotSupportedException("It has a Windows Forms dialog of its own, which isn't supported.");
            return l;
        }

        static void AddParams(List<Param> to, Property q, PaintDotNet.IndirectUI.ControlInfo ui)
        {
            var c = ui?.FindControlForPropertyName(q.Name);
            string label = c?.Text("DisplayName");
            if (string.IsNullOrEmpty(label)) label = c?.Text("Description");
            if (string.IsNullOrEmpty(label)) label = q.Name.ToString();
            label = label.Replace('\t', ' ').Replace('\n', ' ');
            switch (q)
            {
                case BooleanProperty b:
                    var note = c?.Text("Description");
                    to.Add(new Param { Property = q.Name, Kind = "toggle", Label = string.IsNullOrEmpty(note) ? label : note, Max = 1, Default = b.Value ? 1 : 0 });
                    break;
                case StaticListChoiceProperty s:
                    to.Add(new Param { Property = q.Name, Kind = "choice", Label = label, Max = s.ValueChoices.Length - 1, Default = Array.IndexOf(s.ValueChoices, s.Value),
                        Choices = s.ValueChoices.Select(v => (c?.ChoiceName(v) ?? v.ToString()).Replace('\t', ' ')).ToArray() });
                    break;
                case Int32Property i:
                    to.Add(new Param { Property = q.Name, Kind = "number", Label = label, Min = i.MinValue, Max = i.MaxValue, Default = i.Value });
                    break;
                case DoubleProperty d:
                    // Paint-Craft's sliders give whole numbers, so a narrow range is shown in hundredths.
                    double k = d.MaxValue - d.MinValue <= 20 ? 100 : 1;
                    to.Add(new Param { Property = q.Name, Kind = "number", Label = k == 1 ? label : label + " (x100)", Min = d.MinValue * k, Max = d.MaxValue * k, Default = d.Value * k, Scale = k });
                    break;
                case DoubleVectorProperty v:
                    foreach (int part in new[] { 0, 1 })
                    {
                        double lo = part == 0 ? v.MinValueX : v.MinValueY, hi = part == 0 ? v.MaxValueX : v.MaxValueY, at = part == 0 ? v.ValueX : v.ValueY;
                        to.Add(new Param { Property = q.Name, Part = part, Kind = "number", Label = label + (part == 0 ? " X (x100)" : " Y (x100)"), Min = lo * 100, Max = hi * 100, Default = at * 100, Scale = 100 });
                    }
                    break;
            }
            // A property of any other kind, such as text, keeps its default.
        }

        static string ReadLine(Stream s)
        {
            var b = new StringBuilder();
            for (int c; (c = s.ReadByte()) >= 0 && c != '\n';)
            {
                if (b.Length > 65536) throw new IOException("The request is too long.");
                b.Append((char)c);
            }
            return b.ToString();
        }

        static void Send(Stream s, byte status, ReadOnlySpan<byte> body)
        {
            var head = new byte[5];
            head[0] = status;
            BitConverter.TryWriteBytes(head.AsSpan(1), body.Length);
            s.Write(head);
            s.Write(body);
        }

        static void Answer(Stream s)
        {
            var words = ReadLine(s).Split(' ');
            if (words[0] == "LIST")
            {
                var b = new StringBuilder();
                string N(double v) => v.ToString("0.####", CultureInfo.InvariantCulture);
                for (int i = 0; i < Effects.Count; i++)
                {
                    b.Append($"effect\t{i}\t{Effects[i].Group}\t{Effects[i].Name}\n");
                    foreach (var p in Effects[i].Params)
                        b.Append($"param\t{p.Kind}\t{p.Label}\t{N(p.Min)}\t{N(p.Max)}\t{N(p.Default)}{string.Concat(p.Choices.Select(c => "\t" + c))}\n");
                }
                foreach (var e in Errors)
                    b.Append($"error\t{e}\n");
                Send(s, 0, Encoding.UTF8.GetBytes(b.ToString()));
                return;
            }
            if (words[0] != "RUN" || words.Length < 10)
                return;
            int id = int.Parse(words[1]), w = int.Parse(words[2]), h = int.Parse(words[3]);
            var area = new Rectangle(int.Parse(words[4]), int.Parse(words[5]), int.Parse(words[6]), int.Parse(words[7]));
            if (w < 1 || h < 1 || w > MaxSide || h > MaxSide || (long)w * h > 1 << 28)
                return;
            using var from = new Surface(w, h);
            using var to = new Surface(w, h);
            s.ReadExactly(from.Bytes);
            try
            {
                area.Intersect(from.Bounds);
                to.CopySurface(from);
                var values = words.Skip(10).Select(v => double.Parse(v, CultureInfo.InvariantCulture)).ToArray();
                Run(Effects[id], values, from, to, area, uint.Parse(words[8]), uint.Parse(words[9]));
                Send(s, 0, to.Bytes);
            }
            catch (Exception e) when (e is not IOException)
            {
                Send(s, 1, Encoding.UTF8.GetBytes("The plugin failed: " + Reason(e)));
            }
        }

        static void Run(Loaded l, double[] values, Surface from, Surface to, Rectangle area, uint primary, uint secondary)
        {
            using var effect = (Effect)Activator.CreateInstance(l.Type);
            effect.EnvironmentParameters = new EffectEnvironmentParameters(ColorBgra.FromUInt32(primary), ColorBgra.FromUInt32(secondary), 2, new PdnRegion(area), from);
            EffectConfigToken token = null;
            if (effect is PropertyBasedEffect p)
            {
                var all = p.CreatePropertyCollection();
                for (int i = 0; i < l.Params.Count && i < values.Length; i++)
                    all[l.Params[i].Property].Assign(l.Params[i].Part, values[i] / l.Params[i].Scale);
                token = new PropertyBasedEffectConfigToken(all);
            }
            var src = new RenderArgs(from);
            var dst = new RenderArgs(to);
            effect.SetRenderInfo(token, dst, src);
            var flags = effect.Options.Flags;
            if (effect.Options.RenderingSchedule == EffectRenderingSchedule.None || (flags & EffectFlags.SingleRenderCall) != 0)
            {
                effect.Render(token, dst, src, new[] { area }, 0, 1);
                return;
            }
            const int Rows = 16;
            var parts = new List<Rectangle>();
            for (int y = area.Top; y < area.Bottom; y += Rows)
                parts.Add(new Rectangle(area.Left, y, area.Width, Math.Min(Rows, area.Bottom - y)));
            var rois = parts.ToArray();
            if ((flags & EffectFlags.SingleThreaded) != 0)
                for (int i = 0; i < rois.Length; i++)
                    effect.Render(token, dst, src, rois, i, 1);
            else
                Parallel.For(0, rois.Length, i => effect.Render(token, dst, src, rois, i, 1));
        }
    }
}
