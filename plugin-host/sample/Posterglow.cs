// A small effect plugin in paint.net's classic style, used to test the plugin host.
using System.Collections.Generic;
using System.Drawing;
using PaintDotNet;
using PaintDotNet.Effects;
using PaintDotNet.IndirectUI;
using PaintDotNet.PropertySystem;

[PluginSupportInfo(DisplayName = "Posterglow")]
public class Posterglow : PropertyBasedEffect
{
    enum Names { Levels, Glow, Mode, Mirror }
    enum Modes { Lighten, Darken }
    int levels;
    double glow;
    Modes mode;
    bool mirror;
    readonly UserBlendOp screen = new UserBlendOps.ScreenBlendOp(), multiply = new UserBlendOps.MultiplyBlendOp();

    public Posterglow() : base("Posterglow", null, SubmenuNames.Stylize, new EffectOptions { Flags = EffectFlags.Configurable }) { }

    protected override PropertyCollection OnCreatePropertyCollection() => new PropertyCollection(new List<Property>
    {
        new Int32Property(Names.Levels, 5, 2, 32),
        new DoubleProperty(Names.Glow, 0.5, 0, 1),
        StaticListChoiceProperty.CreateForEnum<Modes>(Names.Mode, Modes.Lighten, false),
        new BooleanProperty(Names.Mirror, false),
    });

    protected override ControlInfo OnCreateConfigUI(PropertyCollection props)
    {
        var ui = CreateDefaultConfigUI(props);
        ui.SetPropertyControlValue(Names.Levels, ControlInfoPropertyNames.DisplayName, "Colour levels");
        ui.SetPropertyControlValue(Names.Mirror, ControlInfoPropertyNames.Description, "Mirror left to right");
        ui.FindControlForPropertyName(Names.Mode).SetValueDisplayName(Modes.Lighten, "Lighten (screen)");
        return ui;
    }

    protected override void OnSetRenderInfo(PropertyBasedEffectConfigToken token, RenderArgs dst, RenderArgs src)
    {
        levels = token.GetProperty<Int32Property>(Names.Levels).Value;
        glow = token.GetProperty<DoubleProperty>(Names.Glow).Value;
        mode = (Modes)token.GetProperty<StaticListChoiceProperty>(Names.Mode).Value;
        mirror = token.GetProperty<BooleanProperty>(Names.Mirror).Value;
        base.OnSetRenderInfo(token, dst, src);
    }

    protected override unsafe void OnRender(Rectangle[] rois, int start, int length)
    {
        var src = SrcArgs.Surface;
        var area = EnvironmentParameters.GetSelection(src.Bounds).GetBoundsInt();
        for (int i = start; i < start + length; i++)
            for (int y = rois[i].Top; y < rois[i].Bottom; y++)
            {
                if (IsCancelRequested) return;
                ColorBgra* to = DstArgs.Surface.GetPointAddressUnchecked(rois[i].Left, y);
                for (int x = rois[i].Left; x < rois[i].Right; x++, to++)
                {
                    var c = src[mirror ? area.Left + area.Right - 1 - x : x, y];
                    var p = ColorBgra.FromBgraClamped(Step(c.B), Step(c.G), Step(c.R), c.A);
                    var q = (mode == Modes.Lighten ? screen : multiply).Apply(p, p);
                    *to = ColorBgra.Lerp(p, q, glow);
                }
            }
    }

    int Step(byte v) => (int)(v * (levels - 1) / 255.0 + 0.5) * 255 / (levels - 1);
}
