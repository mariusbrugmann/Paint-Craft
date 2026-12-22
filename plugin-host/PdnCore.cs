// The part of paint.net's classic plugin interface that deals with pixels, written anew from its public
// documentation and from how plugins use it. No code here comes from paint.net.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;

namespace PaintDotNet
{
    [StructLayout(LayoutKind.Explicit)]
    public struct ColorBgra : IEquatable<ColorBgra>
    {
        [FieldOffset(0)] public byte B;
        [FieldOffset(1)] public byte G;
        [FieldOffset(2)] public byte R;
        [FieldOffset(3)] public byte A;
        [FieldOffset(0)] public uint Bgra;

        public const int BlueChannel = 0, GreenChannel = 1, RedChannel = 2, AlphaChannel = 3, SizeOf = 4;

        public byte this[int channel]
        {
            get => channel switch { 0 => B, 1 => G, 2 => R, 3 => A, _ => throw new ArgumentOutOfRangeException(nameof(channel)) };
            set
            {
                switch (channel)
                {
                    case 0: B = value; break;
                    case 1: G = value; break;
                    case 2: R = value; break;
                    case 3: A = value; break;
                    default: throw new ArgumentOutOfRangeException(nameof(channel));
                }
            }
        }

        static byte Clamp(double v) => v <= 0 || double.IsNaN(v) ? (byte)0 : v >= 255 ? (byte)255 : (byte)v;
        public static ColorBgra FromBgra(byte b, byte g, byte r, byte a) => new ColorBgra { B = b, G = g, R = r, A = a };
        public static ColorBgra FromBgr(byte b, byte g, byte r) => FromBgra(b, g, r, 255);
        public static ColorBgra FromBgraClamped(int b, int g, int r, int a) => FromBgra(Clamp(b), Clamp(g), Clamp(r), Clamp(a));
        public static ColorBgra FromBgraClamped(float b, float g, float r, float a) => FromBgra(Clamp(b), Clamp(g), Clamp(r), Clamp(a));
        public static ColorBgra FromBgraClamped(double b, double g, double r, double a) => FromBgra(Clamp(b), Clamp(g), Clamp(r), Clamp(a));
        public static ColorBgra FromUInt32(uint bgra) => new ColorBgra { Bgra = bgra };
        public static ColorBgra FromOpaqueInt32(int bgr) => new ColorBgra { Bgra = (uint)bgr | 0xff000000 };
        public static int ToOpaqueInt32(ColorBgra c) => (int)(c.Bgra & 0xffffff);
        public static ColorBgra FromColor(Color c) => FromBgra(c.B, c.G, c.R, c.A);
        public Color ToColor() => Color.FromArgb(A, R, G, B);
        public ColorBgra NewAlpha(byte a) => FromBgra(B, G, R, a);
        public double GetIntensity() => (0.114 * B + 0.587 * G + 0.299 * R) / 255.0;
        public byte GetIntensityByte() => (byte)((7471 * B + 38470 * G + 19595 * R) >> 16);
        public byte GetMaxColorChannelValue() => Math.Max(B, Math.Max(G, R));
        public byte GetAverageColorChannelValue() => (byte)((B + G + R) / 3);
        public ColorBgra ToPremultipliedAlpha() => FromBgra((byte)(B * A / 255), (byte)(G * A / 255), (byte)(R * A / 255), A);

        public static ColorBgra Lerp(ColorBgra a, ColorBgra b, double t) =>
            FromBgra(Clamp(a.B + (b.B - a.B) * t), Clamp(a.G + (b.G - a.G) * t), Clamp(a.R + (b.R - a.R) * t), Clamp(a.A + (b.A - a.A) * t));
        public static ColorBgra Lerp(ColorBgra a, ColorBgra b, float t) => Lerp(a, b, (double)t);
        public static ColorBgra Blend(ColorBgra a, ColorBgra b, byte t) => Blend(new[] { a, b }, t);
        static ColorBgra Blend(ColorBgra[] c, byte t)
        {
            // Weighs each colour by its alpha.
            double u = 1 - t / 255.0, v = t / 255.0, wa = c[0].A * u, wb = c[1].A * v, w = wa + wb;
            return w <= 0 ? default : FromBgra(Clamp((c[0].B * wa + c[1].B * wb) / w + 0.5), Clamp((c[0].G * wa + c[1].G * wb) / w + 0.5), Clamp((c[0].R * wa + c[1].R * wb) / w + 0.5), Clamp(w + 0.5));
        }
        public static unsafe ColorBgra Blend(ColorBgra* colors, int count) => Blend(new ReadOnlySpan<ColorBgra>(colors, count));
        public static ColorBgra Blend(ColorBgra[] colors) => Blend(new ReadOnlySpan<ColorBgra>(colors));
        static ColorBgra Blend(ReadOnlySpan<ColorBgra> colors)
        {
            long a = 0, b = 0, g = 0, r = 0;
            foreach (var c in colors) { a += c.A; b += c.B * c.A; g += c.G * c.A; r += c.R * c.A; }
            return a == 0 ? default : FromBgra((byte)(b / a), (byte)(g / a), (byte)(r / a), (byte)(a / colors.Length));
        }

        public static bool operator ==(ColorBgra a, ColorBgra b) => a.Bgra == b.Bgra;
        public static bool operator !=(ColorBgra a, ColorBgra b) => a.Bgra != b.Bgra;
        public static implicit operator ColorBgra(Color c) => FromColor(c);
        public static implicit operator Color(ColorBgra c) => c.ToColor();
        public static explicit operator uint(ColorBgra c) => c.Bgra;
        public static explicit operator ColorBgra(uint v) => FromUInt32(v);
        public bool Equals(ColorBgra o) => Bgra == o.Bgra;
        public override bool Equals(object o) => o is ColorBgra c && c.Bgra == Bgra;
        public override int GetHashCode() => (int)Bgra;
        public override string ToString() => $"B: {B}, G: {G}, R: {R}, A: {A}";

        public static ColorBgra Transparent => FromBgra(255, 255, 255, 0);
        public static ColorBgra TransparentBlack => default;
        public static ColorBgra Zero => default;
        public static ColorBgra Black => FromBgr(0, 0, 0);
        public static ColorBgra White => FromBgr(255, 255, 255);
        public static ColorBgra Red => FromBgr(0, 0, 255);
        public static ColorBgra Green => FromBgr(0, 128, 0);
        public static ColorBgra Lime => FromBgr(0, 255, 0);
        public static ColorBgra Blue => FromBgr(255, 0, 0);
        public static ColorBgra Yellow => FromBgr(0, 255, 255);
        public static ColorBgra Cyan => FromBgr(255, 255, 0);
        public static ColorBgra Magenta => FromBgr(255, 0, 255);
        public static ColorBgra Gray => FromBgr(128, 128, 128);
        public static ColorBgra Orange => FromBgr(0, 165, 255);
    }

    public struct RgbColor
    {
        public int Red, Green, Blue;
        public RgbColor(int r, int g, int b) { Red = r; Green = g; Blue = b; }
        public HsvColor ToHsv()
        {
            double r = Red / 255.0, g = Green / 255.0, b = Blue / 255.0, hi = Math.Max(r, Math.Max(g, b)), d = hi - Math.Min(r, Math.Min(g, b));
            double h = d == 0 ? 0 : hi == r ? (g - b) / d : hi == g ? 2 + (b - r) / d : 4 + (r - g) / d;
            h *= 60;
            return new HsvColor((int)(h < 0 ? h + 360 : h), (int)(hi == 0 ? 0 : d / hi * 100), (int)(hi * 100));
        }
        public Color ToColor() => Color.FromArgb(Red, Green, Blue);
        public static RgbColor FromHsv(HsvColor h) => h.ToRgb();
    }

    public struct HsvColor
    {
        public int Hue, Saturation, Value;
        public HsvColor(int h, int s, int v) { Hue = h; Saturation = s; Value = v; }
        public static HsvColor FromColor(Color c) => new RgbColor(c.R, c.G, c.B).ToHsv();
        public Color ToColor() => ToRgb().ToColor();
        public RgbColor ToRgb()
        {
            double h = Hue % 360 / 60.0, s = Saturation / 100.0, v = Value / 100.0;
            int i = (int)Math.Floor(h);
            double f = h - i, p = v * (1 - s), q = v * (1 - s * f), t = v * (1 - s * (1 - f));
            var (r, g, b) = i switch { 0 => (v, t, p), 1 => (q, v, p), 2 => (p, v, t), 3 => (p, q, v), 4 => (t, p, v), _ => (v, p, q) };
            return new RgbColor((int)(r * 255), (int)(g * 255), (int)(b * 255));
        }
    }

    public enum WhichEdge { Left, Right, Top, Bottom }

    public sealed unsafe class Surface : IDisposable, ICloneable
    {
        ColorBgra* scan;
        public Surface(int width, int height)
        {
            if (width < 1 || height < 1) throw new ArgumentOutOfRangeException(nameof(width));
            Width = width;
            Height = height;
            scan = (ColorBgra*)NativeMemory.AllocZeroed((nuint)width * (nuint)height, 4);
        }
        public Surface(Size s) : this(s.Width, s.Height) { }
        ~Surface() => Dispose();
        public void Dispose()
        {
            NativeMemory.Free(scan);
            scan = null;
            GC.SuppressFinalize(this);
        }
        public int Width { get; }
        public int Height { get; }
        public int Stride => Width * 4;
        public Size Size => new Size(Width, Height);
        public Rectangle Bounds => new Rectangle(0, 0, Width, Height);
        public bool IsDisposed => scan == null;
        internal Span<byte> Bytes => new Span<byte>(scan, checked(Width * Height * 4));

        public bool IsVisible(int x, int y) => (uint)x < (uint)Width && (uint)y < (uint)Height;
        public bool IsVisible(Point p) => IsVisible(p.X, p.Y);
        public ColorBgra this[int x, int y]
        {
            get => IsVisible(x, y) ? scan[(long)y * Width + x] : throw new ArgumentOutOfRangeException("(x,y)", $"({x}, {y}) is outside the surface");
            set { if (IsVisible(x, y)) scan[(long)y * Width + x] = value; else throw new ArgumentOutOfRangeException("(x,y)", $"({x}, {y}) is outside the surface"); }
        }
        public ColorBgra this[Point p] { get => this[p.X, p.Y]; set => this[p.X, p.Y] = value; }
        public ColorBgra GetPoint(int x, int y) => this[x, y];
        public ColorBgra GetPointUnchecked(int x, int y) => scan[(long)y * Width + x];
        public ColorBgra* GetPointAddress(int x, int y) => IsVisible(x, y) ? GetPointAddressUnchecked(x, y) : throw new ArgumentOutOfRangeException("(x,y)");
        public ColorBgra* GetPointAddress(Point p) => GetPointAddress(p.X, p.Y);
        public ColorBgra* GetPointAddressUnchecked(int x, int y) => scan + (long)y * Width + x;
        public ColorBgra* GetPointAddressUnchecked(Point p) => GetPointAddressUnchecked(p.X, p.Y);
        public ColorBgra* GetRowAddress(int y) => GetPointAddress(0, y);
        public ColorBgra* GetRowAddressUnchecked(int y) => GetPointAddressUnchecked(0, y);

        static ColorBgra Mix(ColorBgra a, ColorBgra b, ColorBgra c, ColorBgra d, double tx, double ty)
        {
            double wa = (1 - tx) * (1 - ty) * a.A, wb = tx * (1 - ty) * b.A, wc = (1 - tx) * ty * c.A, wd = tx * ty * d.A, w = wa + wb + wc + wd;
            return w < 0.5 ? default : ColorBgra.FromBgraClamped((a.B * wa + b.B * wb + c.B * wc + d.B * wd) / w + 0.5,
                (a.G * wa + b.G * wb + c.G * wc + d.G * wd) / w + 0.5, (a.R * wa + b.R * wb + c.R * wc + d.R * wd) / w + 0.5, w + 0.5);
        }
        ColorBgra Bilinear(double x, double y, Func<int, int, ColorBgra> at)
        {
            if (!double.IsFinite(x) || !double.IsFinite(y) || Math.Abs(x) > 1e9 || Math.Abs(y) > 1e9) return default;
            int x0 = (int)Math.Floor(x), y0 = (int)Math.Floor(y);
            return Mix(at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1), x - x0, y - y0);
        }
        static int Wrap(int v, int n) => (v %= n) < 0 ? v + n : v;
        static int Mirror(int v, int n) { v = Wrap(v, 2 * n); return v < n ? v : 2 * n - 1 - v; }
        public ColorBgra GetBilinearSample(float x, float y) => Bilinear(x, y, (a, b) => IsVisible(a, b) ? this[a, b] : default);
        public ColorBgra GetBilinearSampleClamped(float x, float y) => Bilinear(x, y, (a, b) => this[Math.Clamp(a, 0, Width - 1), Math.Clamp(b, 0, Height - 1)]);
        public ColorBgra GetBilinearSampleWrapped(float x, float y) => Bilinear(x, y, (a, b) => this[Wrap(a, Width), Wrap(b, Height)]);
        public ColorBgra GetBilinearSampleReflected(float x, float y) => Bilinear(x, y, (a, b) => this[Mirror(a, Width), Mirror(b, Height)]);
        public ColorBgra GetBilinearSample(double x, double y) => GetBilinearSample((float)x, (float)y);
        public ColorBgra GetBilinearSampleClamped(double x, double y) => GetBilinearSampleClamped((float)x, (float)y);

        public void Clear(ColorBgra c) => new Span<ColorBgra>(scan, checked(Width * Height)).Fill(c);
        public void Clear() => Clear(default(ColorBgra));
        public void Clear(Rectangle r, ColorBgra c)
        {
            r.Intersect(Bounds);
            for (int y = r.Top; y < r.Bottom; y++) new Span<ColorBgra>(GetPointAddressUnchecked(r.X, y), r.Width).Fill(c);
        }
        public Bitmap CreateAliasedBitmap() => CreateAliasedBitmap(Bounds);
        /// <summary>This is a copy, so drawing on it doesn't change the surface.</summary>
        public Bitmap CreateAliasedBitmap(Rectangle r)
        {
            r.Intersect(Bounds);
            var b = new Bitmap(r.Width, r.Height);
            for (int y = 0; y < r.Height; y++)
                for (int x = 0; x < r.Width; x++)
                    b.SetPixel(x, y, this[r.X + x, r.Y + y].ToColor());
            return b;
        }
        public static Surface CopyFromBitmap(Bitmap b)
        {
            var s = new Surface(b.Width, b.Height);
            for (int y = 0; y < b.Height; y++)
                for (int x = 0; x < b.Width; x++)
                    s[x, y] = ColorBgra.FromColor(b.GetPixel(x, y));
            return s;
        }
        public Surface Clone()
        {
            var s = new Surface(Width, Height);
            Bytes.CopyTo(s.Bytes);
            return s;
        }
        object ICloneable.Clone() => Clone();
        public void CopySurface(Surface from) => CopySurface(from, Point.Empty, from.Bounds);
        public void CopySurface(Surface from, Point to) => CopySurface(from, to, from.Bounds);
        public void CopySurface(Surface from, Rectangle roi) => CopySurface(from, Point.Empty, roi);
        public void CopySurface(Surface from, Point to, Rectangle roi)
        {
            roi.Intersect(from.Bounds);
            var d = Rectangle.Intersect(new Rectangle(to, roi.Size), Bounds);
            for (int y = 0; y < d.Height; y++)
                new Span<ColorBgra>(from.GetPointAddressUnchecked(roi.X + d.X - to.X, roi.Y + d.Y - to.Y + y), d.Width).CopyTo(new Span<ColorBgra>(GetPointAddressUnchecked(d.X, d.Y + y), d.Width));
        }
        public void CopySurface(Surface from, Rectangle[] rois) => CopySurface(from, rois, 0, rois.Length);
        public void CopySurface(Surface from, Rectangle[] rois, int start, int length)
        {
            for (int i = start; i < start + length; i++) CopySurface(from, rois[i].Location, rois[i]);
        }
        public void CopySurface(Surface from, PdnRegion region) => CopySurface(from, region.GetRegionScansReadOnlyInt());
        public void FitSurface(ResamplingAlgorithm how, Surface from)
        {
            for (int y = 0; y < Height; y++)
                for (int x = 0; x < Width; x++)
                {
                    float sx = (x + 0.5f) * from.Width / Width, sy = (y + 0.5f) * from.Height / Height;
                    this[x, y] = how == ResamplingAlgorithm.NearestNeighbor ? from[(int)sx, (int)sy] : from.GetBilinearSampleClamped(sx - 0.5f, sy - 0.5f);
                }
        }
    }

    public abstract class ImageResource
    {
        public abstract Image Reference { get; }
        public Image GetCopy() => new Bitmap(Reference);
        public static ImageResource FromImage(Image i) => new Held(i);
        sealed class Held : ImageResource { readonly Image i; public Held(Image i) { this.i = i; } public override Image Reference => i; }
    }

    public enum ResamplingAlgorithm { NearestNeighbor, Bilinear, Bicubic, SuperSampling, Fant }

    public sealed class RenderArgs : IDisposable
    {
        public RenderArgs(Surface s) { Surface = s; }
        public Surface Surface { get; }
        public Rectangle Bounds => Surface.Bounds;
        public Size Size => Surface.Size;
        public int Width => Surface.Width;
        public int Height => Surface.Height;
        public void Dispose() { }
    }

    public sealed class PdnRegion : IDisposable
    {
        readonly Rectangle r;
        public PdnRegion() { }
        public PdnRegion(Rectangle r) { this.r = r; }
        public Rectangle GetBoundsInt() => r;
        public Rectangle[] GetRegionScansReadOnlyInt() => r.IsEmpty ? Array.Empty<Rectangle>() : new[] { r };
        public bool IsVisible(int x, int y) => r.Contains(x, y);
        public bool IsVisible(Point p) => r.Contains(p);
        public PdnRegion Clone() => new PdnRegion(r);
        public void Dispose() { }
    }

    [Serializable]
    public struct Pair<T, U>
    {
        public Pair(T first, U second) { First = first; Second = second; }
        public T First { get; }
        public U Second { get; }
    }
    public static class Pair
    {
        public static Pair<T, U> Create<T, U>(T a, U b) => new Pair<T, U>(a, b);
    }

    public static class Int32Util
    {
        public static int Clamp(int v, int lo, int hi) => v < lo ? lo : v > hi ? hi : v;
        public static byte ClampToByte(int v) => (byte)Clamp(v, 0, 255);
    }
    public static class DoubleUtil
    {
        public static double Clamp(double v, double lo, double hi) => v < lo ? lo : v > hi ? hi : v;
        public static byte ClampToByte(double v) => (byte)Clamp(v, 0, 255);
        public static double Lerp(double a, double b, double t) => a + (b - a) * t;
    }
    public static class FloatUtil
    {
        public static float Clamp(float v, float lo, float hi) => v < lo ? lo : v > hi ? hi : v;
        public static byte ClampToByte(float v) => (byte)Clamp(v, 0, 255);
    }
    public static class ByteUtil
    {
        public static byte FastScale(byte a, byte b) { int t = a * b + 128; return (byte)((t + (t >> 8)) >> 8); }
    }
    public static class Utility
    {
        public static int Clamp(int v, int lo, int hi) => Int32Util.Clamp(v, lo, hi);
        public static double Clamp(double v, double lo, double hi) => DoubleUtil.Clamp(v, lo, hi);
        public static float Clamp(float v, float lo, float hi) => FloatUtil.Clamp(v, lo, hi);
        public static byte ClampToByte(int v) => Int32Util.ClampToByte(v);
        public static byte ClampToByte(double v) => DoubleUtil.ClampToByte(v);
        public static byte ClampToByte(float v) => FloatUtil.ClampToByte(v);
        public static double Lerp(double a, double b, double t) => a + (b - a) * t;
        public static float Lerp(float a, float b, float t) => a + (b - a) * t;
        public static byte FastScaleByteByByte(byte a, byte b) => ByteUtil.FastScale(a, b);
    }

    public interface IPluginSupportInfo
    {
        string Author { get; }
        string Copyright { get; }
        string DisplayName { get; }
        Version Version { get; }
        Uri WebsiteUri { get; }
    }
    [AttributeUsage(AttributeTargets.Class | AttributeTargets.Assembly)]
    public sealed class PluginSupportInfoAttribute : Attribute
    {
        public PluginSupportInfoAttribute() { }
        public PluginSupportInfoAttribute(Type provider) { }
        public string DisplayName { get; set; }
        public string Author { get; set; }
        public string Copyright { get; set; }
        public string WebsiteUri { get; set; }
    }

    public abstract class PixelOp { }
    public abstract unsafe class UnaryPixelOp : PixelOp
    {
        public abstract ColorBgra Apply(ColorBgra c);
        public void Apply(Surface dst, Surface src, Rectangle roi)
        {
            for (int y = roi.Top; y < roi.Bottom; y++)
                for (int x = roi.Left; x < roi.Right; x++)
                    dst[x, y] = Apply(src[x, y]);
        }
        public void Apply(Surface dst, Surface src, Rectangle[] rois, int start, int length)
        {
            for (int i = start; i < start + length; i++) Apply(dst, src, rois[i]);
        }
        public void Apply(ColorBgra* dst, ColorBgra* src, int n) { while (--n >= 0) *dst++ = Apply(*src++); }
        public void Apply(ColorBgra* p, int n) => Apply(p, p, n);
    }
    public abstract unsafe class BinaryPixelOp : PixelOp
    {
        public abstract ColorBgra Apply(ColorBgra below, ColorBgra above);
        public void Apply(Surface dst, Surface below, Surface above, Rectangle roi)
        {
            for (int y = roi.Top; y < roi.Bottom; y++)
                for (int x = roi.Left; x < roi.Right; x++)
                    dst[x, y] = Apply(below[x, y], above[x, y]);
        }
        public void Apply(ColorBgra* dst, ColorBgra* below, ColorBgra* above, int n) { while (--n >= 0) *dst++ = Apply(*below++, *above++); }
        public void Apply(ColorBgra* dst, ColorBgra* above, int n) => Apply(dst, dst, above, n);
    }

    public static class UnaryPixelOps
    {
        public sealed class Identity : UnaryPixelOp { public override ColorBgra Apply(ColorBgra c) => c; }
        public sealed class Invert : UnaryPixelOp { public override ColorBgra Apply(ColorBgra c) => ColorBgra.FromBgra((byte)(255 - c.B), (byte)(255 - c.G), (byte)(255 - c.R), c.A); }
        public sealed class Desaturate : UnaryPixelOp { public override ColorBgra Apply(ColorBgra c) { byte i = c.GetIntensityByte(); return ColorBgra.FromBgra(i, i, i, c.A); } }
        public sealed class SetAlphaChannelTo255 : UnaryPixelOp { public override ColorBgra Apply(ColorBgra c) => c.NewAlpha(255); }
        public sealed class Constant : UnaryPixelOp { readonly ColorBgra k; public Constant(ColorBgra k) { this.k = k; } public override ColorBgra Apply(ColorBgra c) => k; }
        public sealed class HueSaturationLightness : UnaryPixelOp
        {
            readonly int hue, saturation, lightness;
            public HueSaturationLightness(int hue, int saturation, int lightness) { this.hue = hue; this.saturation = saturation; this.lightness = lightness; }
            public override ColorBgra Apply(ColorBgra c)
            {
                double grey = c.GetIntensityByte(), s = saturation / 100.0;
                byte F(byte v) => DoubleUtil.ClampToByte(grey + (v - grey) * s);
                var h = HsvColor.FromColor(Color.FromArgb(F(c.R), F(c.G), F(c.B)));
                h.Hue = ((h.Hue + hue) % 360 + 360) % 360;
                var q = h.ToColor();
                double t = Math.Abs(lightness) / 100.0, to = lightness > 0 ? 255 : 0;
                return ColorBgra.FromBgraClamped(q.B + (to - q.B) * t, q.G + (to - q.G) * t, q.R + (to - q.R) * t, c.A);
            }
        }
    }

    public abstract class UserBlendOp : BinaryPixelOp
    {
        public virtual UserBlendOp CreateWithOpacity(int opacity) => new Faded(this, opacity);
        sealed class Faded : UserBlendOp
        {
            readonly UserBlendOp op;
            readonly int opacity;
            public Faded(UserBlendOp op, int opacity) { this.op = op; this.opacity = opacity; }
            public override ColorBgra Apply(ColorBgra a, ColorBgra b) => op.Apply(a, b.NewAlpha(ByteUtil.FastScale(b.A, (byte)opacity)));
        }
    }
    public static class UserBlendOps
    {
        public abstract class Channelwise : UserBlendOp
        {
            protected abstract int F(int a, int b);
            public override ColorBgra Apply(ColorBgra a, ColorBgra b)
            {
                double wa = a.A / 255.0, wb = b.A / 255.0, w = wa + wb - wa * wb;
                if (w <= 0) return default;
                double M(byte x, byte y) => ((1 - wb) * wa * x + (1 - wa) * wb * y + wa * wb * Math.Clamp(F(x, y), 0, 255)) / w + 0.5;
                return ColorBgra.FromBgraClamped(M(a.B, b.B), M(a.G, b.G), M(a.R, b.R), w * 255 + 0.5);
            }
        }
        public class NormalBlendOp : Channelwise { public static ColorBgra ApplyStatic(ColorBgra a, ColorBgra b) => new NormalBlendOp().Apply(a, b); protected override int F(int a, int b) => b; }
        public sealed class MultiplyBlendOp : Channelwise { protected override int F(int a, int b) => a * b / 255; }
        public sealed class AdditiveBlendOp : Channelwise { protected override int F(int a, int b) => a + b; }
        public sealed class ColorBurnBlendOp : Channelwise { protected override int F(int a, int b) => b == 0 ? 0 : 255 - (255 - a) * 255 / b; }
        public sealed class ColorDodgeBlendOp : Channelwise { protected override int F(int a, int b) => b == 255 ? 255 : a * 255 / (255 - b); }
        public sealed class ReflectBlendOp : Channelwise { protected override int F(int a, int b) => b == 255 ? 255 : a * a / (255 - b); }
        public sealed class GlowBlendOp : Channelwise { protected override int F(int a, int b) => a == 255 ? 255 : b * b / (255 - a); }
        public sealed class OverlayBlendOp : Channelwise { protected override int F(int a, int b) => a < 128 ? 2 * a * b / 255 : 255 - 2 * (255 - a) * (255 - b) / 255; }
        public sealed class DifferenceBlendOp : Channelwise { protected override int F(int a, int b) => Math.Abs(a - b); }
        public sealed class NegationBlendOp : Channelwise { protected override int F(int a, int b) => 255 - Math.Abs(255 - a - b); }
        public sealed class LightenBlendOp : Channelwise { protected override int F(int a, int b) => Math.Max(a, b); }
        public sealed class DarkenBlendOp : Channelwise { protected override int F(int a, int b) => Math.Min(a, b); }
        public sealed class ScreenBlendOp : Channelwise { protected override int F(int a, int b) => a + b - a * b / 255; }
        public sealed class XorBlendOp : Channelwise { protected override int F(int a, int b) => a ^ b; }
    }
}
