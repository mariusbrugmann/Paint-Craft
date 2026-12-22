// A second test plugin. It draws a shape with System.Drawing and blurs it with paint.net's own effect.
using System.Drawing;
using System.Drawing.Drawing2D;
using PaintDotNet;
using PaintDotNet.Effects;
using PaintDotNet.PropertySystem;

public class SoftDisc : PropertyBasedEffect
{
    enum Names { Softness, Centre }
    readonly GaussianBlurEffect blur = new GaussianBlurEffect();
    readonly UserBlendOp over = new UserBlendOps.NormalBlendOp();
    Surface disc;

    public SoftDisc() : base("Soft Disc", new Bitmap(16, 16), SubmenuNames.Render, EffectFlags.Configurable) { }

    protected override PropertyCollection OnCreatePropertyCollection() => new PropertyCollection(new Property[]
    {
        new Int32Property(Names.Softness, 12, 0, 100),
        new DoubleVectorProperty(Names.Centre, Pair.Create(0.0, 0.0), Pair.Create(-1.0, -1.0), Pair.Create(1.0, 1.0)),
    });

    protected override void OnSetRenderInfo(PropertyBasedEffectConfigToken token, RenderArgs dst, RenderArgs src)
    {
        var at = token.GetProperty<DoubleVectorProperty>(Names.Centre).Value;
        int w = src.Width, h = src.Height, d = System.Math.Min(w, h) / 2;
        var b = new Bitmap(w, h);
        using (var g = Graphics.FromImage(b))
        {
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.FillEllipse(new SolidBrush(EnvironmentParameters.PrimaryColor.ToColor()), (float)((w - d) / 2 + at.First * w / 2), (float)((h - d) / 2 + at.Second * h / 2), d, d);
        }
        disc = Surface.CopyFromBitmap(b);
        var p = blur.CreatePropertyCollection();
        p[GaussianBlurEffect.PropertyNames.Radius].Value = token.GetProperty<Int32Property>(Names.Softness).Value;
        blur.SetRenderInfo(new PropertyBasedEffectConfigToken(p), dst, new RenderArgs(disc));
        base.OnSetRenderInfo(token, dst, src);
    }

    protected override void OnRender(Rectangle[] rois, int start, int length)
    {
        blur.Render(rois, start, length, SrcArgs, DstArgs, over);
    }
}

static class Steps
{
    // Blurs into the destination, and then lays that over the source.
    public static void Render(this GaussianBlurEffect blur, Rectangle[] rois, int start, int length, RenderArgs src, RenderArgs dst, UserBlendOp over)
    {
        blur.Render(null, dst, src, rois, start, length);
        for (int i = start; i < start + length; i++) over.Apply(dst.Surface, src.Surface, dst.Surface, rois[i]);
    }
}
