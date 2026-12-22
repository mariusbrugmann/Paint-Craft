// A small part of System.Drawing, which .NET has only on Windows. Plugins use it for their icon and,
// now and then, to draw a simple shape. Edges aren't smoothed.
using System;

namespace System.Drawing
{
    public abstract class Image : MarshalByRefObject, IDisposable, ICloneable
    {
        internal int[] Pixels;
        public int Width { get; internal set; }
        public int Height { get; internal set; }
        public Size Size => new Size(Width, Height);
        public static Image FromStream(System.IO.Stream s) => new Bitmap(s);
        public object Clone() => new Bitmap(this);
        public void Dispose() { }
    }

    public sealed class Bitmap : Image
    {
        public Bitmap(int w, int h)
        {
            if (w < 1 || h < 1) throw new ArgumentException("A bitmap can't be empty.");
            Width = w; Height = h; Pixels = new int[checked(w * h)];
        }
        public Bitmap(int w, int h, Imaging.PixelFormat format) : this(w, h) { }
        // Paint-Craft doesn't show icons, so one from a file or a resource isn't decoded.
        public Bitmap(string file) : this(16, 16) { }
        public Bitmap(Type type, string resource) : this(16, 16) { }
        public Bitmap(System.IO.Stream s) : this(16, 16) { }
        public Bitmap(Image i) : this(i.Width, i.Height) { i.Pixels.CopyTo(Pixels, 0); }
        int At(int x, int y) => (uint)x < (uint)Width && (uint)y < (uint)Height ? y * Width + x : throw new ArgumentOutOfRangeException(nameof(x));
        public Color GetPixel(int x, int y) => Color.FromArgb(Pixels[At(x, y)]);
        public void SetPixel(int x, int y, Color c) => Pixels[At(x, y)] = c.ToArgb();
    }

    public abstract class Brush : IDisposable { public void Dispose() { } }
    public sealed class SolidBrush : Brush
    {
        public SolidBrush(Color c) { Color = c; }
        public Color Color { get; set; }
    }
    public static class Brushes
    {
        public static Brush Black => new SolidBrush(Color.Black);
        public static Brush White => new SolidBrush(Color.White);
        public static Brush Transparent => new SolidBrush(Color.Transparent);
        public static Brush Gray => new SolidBrush(Color.Gray);
        public static Brush Red => new SolidBrush(Color.Red);
        public static Brush Green => new SolidBrush(Color.Green);
        public static Brush Blue => new SolidBrush(Color.Blue);
    }

    public sealed class Graphics : IDisposable
    {
        readonly Image to;
        Graphics(Image i) { to = i; }
        public static Graphics FromImage(Image i) => new Graphics(i);
        public Drawing2D.PixelOffsetMode PixelOffsetMode { get; set; }
        public Drawing2D.SmoothingMode SmoothingMode { get; set; }
        public Drawing2D.InterpolationMode InterpolationMode { get; set; }
        public Drawing2D.CompositingMode CompositingMode { get; set; }
        public Drawing2D.CompositingQuality CompositingQuality { get; set; }
        public void Dispose() { }
        public void Clear(Color c) => Array.Fill(to.Pixels, c.ToArgb());

        void Put(int x, int y, int top)
        {
            if ((uint)x >= (uint)to.Width || (uint)y >= (uint)to.Height) return;
            ref int below = ref to.Pixels[y * to.Width + x];
            int a = (int)((uint)top >> 24), b = (int)((uint)below >> 24);
            if (a == 255 || CompositingMode == Drawing2D.CompositingMode.SourceCopy) { below = top; return; }
            if (a == 0) return;
            int w = a * 255 + b * (255 - a), under = below;
            int M(int s) => ((top >> s & 255) * a * 255 + (under >> s & 255) * b * (255 - a)) / w;
            below = (w / 255) << 24 | M(16) << 16 | M(8) << 8 | M(0);
        }
        // Fills each pixel whose middle is inside.
        void Fill(Brush brush, float x, float y, float w, float h, Func<double, double, bool> inside)
        {
            int c = brush is SolidBrush s ? s.Color.ToArgb() : throw new NotSupportedException("Only solid brushes are supported.");
            for (int j = Math.Max(0, (int)Math.Floor(y)); j < Math.Min(to.Height, (int)Math.Ceiling(y + h)); j++)
                for (int i = Math.Max(0, (int)Math.Floor(x)); i < Math.Min(to.Width, (int)Math.Ceiling(x + w)); i++)
                    if (inside((i + 0.5 - x) / w, (j + 0.5 - y) / h)) Put(i, j, c);
        }
        public void FillRectangle(Brush b, float x, float y, float w, float h) => Fill(b, x, y, w, h, (u, v) => u >= 0 && u < 1 && v >= 0 && v < 1);
        public void FillRectangle(Brush b, int x, int y, int w, int h) => FillRectangle(b, (float)x, y, w, h);
        public void FillRectangle(Brush b, Rectangle r) => FillRectangle(b, (float)r.X, r.Y, r.Width, r.Height);
        public void FillEllipse(Brush b, float x, float y, float w, float h) => Fill(b, x, y, w, h, (u, v) => (2 * u - 1) * (2 * u - 1) + (2 * v - 1) * (2 * v - 1) <= 1);
        public void FillEllipse(Brush b, int x, int y, int w, int h) => FillEllipse(b, (float)x, y, w, h);
        public void FillEllipse(Brush b, Rectangle r) => FillEllipse(b, (float)r.X, r.Y, r.Width, r.Height);
        public void DrawImage(Image i, int x, int y) => DrawImage(i, x, y, i.Width, i.Height);
        public void DrawImage(Image i, Point p) => DrawImage(i, p.X, p.Y);
        public void DrawImage(Image i, Rectangle r) => DrawImage(i, r.X, r.Y, r.Width, r.Height);
        public void DrawImage(Image i, int x, int y, int w, int h)
        {
            for (int v = 0; v < h; v++)
                for (int u = 0; u < w; u++)
                    Put(x + u, y + v, i.Pixels[(int)((long)v * i.Height / h) * i.Width + (int)((long)u * i.Width / w)]);
        }
    }
}

namespace System.Drawing.Drawing2D
{
    public enum PixelOffsetMode { Default = 0, HighSpeed = 1, HighQuality = 2, None = 3, Half = 4, Invalid = -1 }
    public enum SmoothingMode { Default = 0, HighSpeed = 1, HighQuality = 2, None = 3, AntiAlias = 4, Invalid = -1 }
    public enum InterpolationMode { Default = 0, Low = 1, High = 2, Bilinear = 3, Bicubic = 4, NearestNeighbor = 5, HighQualityBilinear = 6, HighQualityBicubic = 7, Invalid = -1 }
    public enum CompositingMode { SourceOver = 0, SourceCopy = 1 }
    public enum CompositingQuality { Default = 0, HighSpeed = 1, HighQuality = 2, GammaCorrected = 3, AssumeLinear = 4, Invalid = -1 }
}

namespace System.Drawing.Imaging
{
    public enum PixelFormat { Format24bppRgb = 0x21808, Format32bppRgb = 0x22009, Format32bppArgb = 0x26200a, Format32bppPArgb = 0xe200b }
}
