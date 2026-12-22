// The part of paint.net's classic plugin interface that deals with effects and their settings.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using PaintDotNet.IndirectUI;
using PaintDotNet.PropertySystem;

namespace PaintDotNet.PropertySystem
{
    public abstract class Property : ICloneable
    {
        protected Property(object name, Type type, object value, bool readOnly) { Name = name; ValueType = type; DefaultValue = held = value; ReadOnly = readOnly; }
        object held;
        public object Name { get; }
        public Type ValueType { get; }
        public object DefaultValue { get; }
        public bool ReadOnly { get; set; }
        public object Value { get => held; set { held = Check(value); ValueChanged?.Invoke(this, EventArgs.Empty); } }
        public event EventHandler ValueChanged;
        protected virtual object Check(object v) => v;
        /// <summary>Sets a part of the value from a slider's number.</summary>
        internal virtual void Assign(int part, double v) { }
        public Property Clone() => (Property)MemberwiseClone();
        object ICloneable.Clone() => Clone();
    }
    public abstract class Property<T> : Property
    {
        protected Property(object name, T value, bool readOnly) : base(name, typeof(T), value, readOnly) { }
        public new T Value { get => (T)base.Value; set => base.Value = value; }
        public new T DefaultValue => (T)base.DefaultValue;
    }
    public abstract class ScalarProperty<T> : Property<T> where T : struct, IComparable<T>
    {
        protected ScalarProperty(object name, T value, T min, T max, bool readOnly) : base(name, value, readOnly) { MinValue = min; MaxValue = max; }
        public T MinValue { get; }
        public T MaxValue { get; }
        protected override object Check(object v) { var t = (T)v; return t.CompareTo(MinValue) < 0 ? MinValue : t.CompareTo(MaxValue) > 0 ? MaxValue : t; }
    }
    public sealed class Int32Property : ScalarProperty<int>
    {
        public Int32Property(object name) : this(name, 0) { }
        public Int32Property(object name, int value) : this(name, value, int.MinValue, int.MaxValue) { }
        public Int32Property(object name, int value, int min, int max) : this(name, value, min, max, false) { }
        public Int32Property(object name, int value, int min, int max, bool readOnly) : base(name, value, min, max, readOnly) { }
        internal override void Assign(int part, double v) => Value = (int)Math.Round(v);
    }
    public sealed class DoubleProperty : ScalarProperty<double>
    {
        public DoubleProperty(object name) : this(name, 0) { }
        public DoubleProperty(object name, double value) : this(name, value, double.MinValue, double.MaxValue) { }
        public DoubleProperty(object name, double value, double min, double max) : this(name, value, min, max, false) { }
        public DoubleProperty(object name, double value, double min, double max, bool readOnly) : base(name, value, min, max, readOnly) { }
        internal override void Assign(int part, double v) => Value = v;
    }
    public sealed class BooleanProperty : ScalarProperty<bool>
    {
        public BooleanProperty(object name) : this(name, false) { }
        public BooleanProperty(object name, bool value) : this(name, value, false) { }
        public BooleanProperty(object name, bool value, bool readOnly) : base(name, value, false, true, readOnly) { }
        internal override void Assign(int part, double v) => Value = v != 0;
    }
    public sealed class StringProperty : Property<string>
    {
        public StringProperty(object name) : this(name, "") { }
        public StringProperty(object name, string value) : this(name, value, 32767) { }
        public StringProperty(object name, string value, int most) : this(name, value, most, false) { }
        public StringProperty(object name, string value, int most, bool readOnly) : base(name, value, readOnly) { MaxLength = most; }
        public int MaxLength { get; }
    }
    public sealed class UriProperty : Property<Uri>
    {
        public UriProperty(object name, Uri value) : this(name, value, false) { }
        public UriProperty(object name, Uri value, bool readOnly) : base(name, value, readOnly) { }
    }
    public sealed class DoubleVectorProperty : Property<Pair<double, double>>
    {
        public DoubleVectorProperty(object name) : this(name, Pair.Create(0.0, 0.0)) { }
        public DoubleVectorProperty(object name, Pair<double, double> value) : this(name, value, Pair.Create(-1.0, -1.0), Pair.Create(1.0, 1.0)) { }
        public DoubleVectorProperty(object name, Pair<double, double> value, Pair<double, double> min, Pair<double, double> max) : this(name, value, min, max, false) { }
        public DoubleVectorProperty(object name, Pair<double, double> value, Pair<double, double> min, Pair<double, double> max, bool readOnly) : base(name, value, readOnly) { MinValue = min; MaxValue = max; }
        public Pair<double, double> MinValue { get; }
        public Pair<double, double> MaxValue { get; }
        public double MinValueX => MinValue.First;
        public double MinValueY => MinValue.Second;
        public double MaxValueX => MaxValue.First;
        public double MaxValueY => MaxValue.Second;
        public double ValueX => Value.First;
        public double ValueY => Value.Second;
        internal override void Assign(int part, double v) => Value = part == 0 ? Pair.Create(v, ValueY) : Pair.Create(ValueX, v);
    }
    public sealed class StaticListChoiceProperty : Property<object>
    {
        public StaticListChoiceProperty(object name, object[] choices) : this(name, choices, 0) { }
        public StaticListChoiceProperty(object name, object[] choices, int at) : this(name, choices, at, false) { }
        public StaticListChoiceProperty(object name, object[] choices, int at, bool readOnly) : base(name, choices[at], readOnly) { ValueChoices = choices; }
        public object[] ValueChoices { get; }
        internal override void Assign(int part, double v) => Value = ValueChoices[Math.Clamp((int)v, 0, ValueChoices.Length - 1)];
        public static StaticListChoiceProperty CreateForEnum<TEnum>(object name, TEnum value) where TEnum : struct => CreateForEnum(name, value, false);
        public static StaticListChoiceProperty CreateForEnum<TEnum>(object name, TEnum value, bool readOnly) where TEnum : struct => CreateForEnum(typeof(TEnum), name, value, readOnly);
        public static StaticListChoiceProperty CreateForEnum(Type type, object name, object value, bool readOnly)
        {
            var all = Enum.GetValues(type).Cast<object>().ToArray();
            return new StaticListChoiceProperty(name, all, Math.Max(0, Array.IndexOf(all, value)), readOnly);
        }
    }

    public abstract class PropertyCollectionRule { }
    // Rules grey out or link controls. Paint-Craft shows every control, so these have nothing to do.
    public sealed class ReadOnlyBoundToBooleanRule : PropertyCollectionRule
    {
        public ReadOnlyBoundToBooleanRule(object target, object source, bool inverse) { }
        public ReadOnlyBoundToBooleanRule(Property target, BooleanProperty source, bool inverse) { }
    }
    public sealed class ReadOnlyBoundToValueRule<TValue, TProperty> : PropertyCollectionRule where TProperty : Property<TValue>
    {
        public ReadOnlyBoundToValueRule(object target, object source, TValue value, bool inverse) { }
        public ReadOnlyBoundToValueRule(object target, object source, TValue[] values, bool inverse) { }
    }
    public sealed class LinkValuesBasedOnBooleanRule<TValue, TProperty> : PropertyCollectionRule where TValue : struct, IComparable<TValue> where TProperty : ScalarProperty<TValue>
    {
        public LinkValuesBasedOnBooleanRule(object[] targets, object source, bool inverse) { }
    }

    public sealed class PropertyCollection : IEnumerable<Property>, ICloneable
    {
        readonly List<Property> all;
        public PropertyCollection(IEnumerable<Property> properties) { all = properties.ToList(); }
        public PropertyCollection(IEnumerable<Property> properties, IEnumerable<PropertyCollectionRule> rules) : this(properties) { }
        public static PropertyCollection CreateEmpty() => new PropertyCollection(Array.Empty<Property>());
        public Property this[object name] => all.FirstOrDefault(p => p.Name.Equals(name));
        public int Count => all.Count;
        public IEnumerable<Property> Properties => all;
        public IEnumerable<object> PropertyNames => all.Select(p => p.Name);
        public PropertyCollection Clone() => new PropertyCollection(all.Select(p => p.Clone()));
        object ICloneable.Clone() => Clone();
        public IEnumerator<Property> GetEnumerator() => all.GetEnumerator();
        IEnumerator IEnumerable.GetEnumerator() => all.GetEnumerator();
    }
}

namespace PaintDotNet.IndirectUI
{
    public enum PropertyControlType { AngleChooser, CheckBox, PanAndSlider, Slider, IncrementButton, DropDown, TextBox, RadioButton, ColorWheel, RollBallAndSliders, FileChooser, Label, LinkLabel }

    public enum ControlInfoPropertyNames
    {
        DisplayName, Description, ButtonText, ControlColors, ControlStyle, DecimalPlaces, DownAlignment, FileTypes, Multiline, RangeWraps, ShowHeaderLine, ShowResetButton,
        SliderLargeChange, SliderLargeChangeX, SliderLargeChangeY, SliderShowTickMarks, SliderShowTickMarksX, SliderShowTickMarksY, SliderSmallChange, SliderSmallChangeX,
        SliderSmallChangeY, StaticImageUnderlay, UpDownIncrement, UpDownIncrementX, UpDownIncrementY, UseExponentialScale, WindowHelpContent, WindowHelpContentType, WindowIsSizable,
        WindowTitle, WindowWidthScale,
    }

    /// <summary>A setting of a control. Any may be set, and only the ones that Paint-Craft shows are read.</summary>
    public sealed class ControlProperty { public object Value { get; set; } }
    public sealed class ControlProperties
    {
        internal readonly Dictionary<string, ControlProperty> All = new Dictionary<string, ControlProperty>();
        public ControlProperty this[object name] => All.TryGetValue(name.ToString(), out var p) ? p : All[name.ToString()] = new ControlProperty();
    }

    public abstract class ControlInfo
    {
        public ControlProperties ControlProperties { get; } = new ControlProperties();
        public virtual PropertyControlInfo FindControlForPropertyName(object name) => null;
        public bool SetPropertyControlValue(object property, object setting, object value)
        {
            var c = FindControlForPropertyName(property);
            if (c == null) return false;
            c.ControlProperties[setting].Value = value;
            return true;
        }
        public bool SetPropertyControlType(object property, PropertyControlType type) => FindControlForPropertyName(property) != null;
        internal string Text(string setting) => ControlProperties.All.TryGetValue(setting, out var p) ? p.Value as string : null;
    }
    public sealed class PropertyControlInfo : ControlInfo
    {
        readonly Dictionary<object, string> names = new Dictionary<object, string>();
        internal PropertyControlInfo(Property p) { Property = p; }
        public Property Property { get; }
        public void SetValueDisplayName(object value, string name) => names[value] = name;
        internal string ChoiceName(object value) => names.TryGetValue(value, out var n) ? n : null;
        public override PropertyControlInfo FindControlForPropertyName(object name) => Property.Name.Equals(name) ? this : null;
        public static PropertyControlInfo CreateFor(Property p) => new PropertyControlInfo(p);
    }
    public sealed class PanelControlInfo : ControlInfo
    {
        readonly List<ControlInfo> children = new List<ControlInfo>();
        public void AddChildControl(ControlInfo c) => children.Add(c);
        public IList<ControlInfo> ChildControls => children;
        public override PropertyControlInfo FindControlForPropertyName(object name) => children.Select(c => c.FindControlForPropertyName(name)).FirstOrDefault(c => c != null);
    }
}

namespace PaintDotNet.Effects
{
    [Flags]
    public enum EffectFlags { None = 0, Configurable = 1, SingleThreaded = 2, SingleRenderCall = 4 }
    public enum EffectRenderingSchedule { None = 0, SmallHorizontalStrips = 1, SquareTiles = 2, HorizontalStrips = 3 }

    public struct EffectOptions
    {
        public EffectFlags Flags { get; set; }
        EffectRenderingSchedule? schedule;
        public EffectRenderingSchedule RenderingSchedule { get => schedule ?? EffectRenderingSchedule.SquareTiles; set => schedule = value; }
        public static EffectOptions Create() => default;
    }

    public static class SubmenuNames
    {
        public static string Artistic => "Artistic";
        public static string Blurs => "Blurs";
        public static string Color => "Color";
        public static string Distort => "Distort";
        public static string Noise => "Noise";
        public static string Object => "Object";
        public static string Photo => "Photo";
        public static string Render => "Render";
        public static string Stylize => "Stylize";
    }

    public enum EffectCategory { Effect, Adjustment, DoNotDisplay }
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class EffectCategoryAttribute : Attribute { public EffectCategoryAttribute(EffectCategory c) { Category = c; } public EffectCategory Category { get; } }

    public sealed class EffectEnvironmentParameters : IDisposable
    {
        readonly PdnRegion selection;
        public EffectEnvironmentParameters(ColorBgra primary, ColorBgra secondary, float width, PdnRegion selection, Surface source)
        {
            PrimaryColor = primary; SecondaryColor = secondary; BrushWidth = width; this.selection = selection; SourceSurface = source;
        }
        internal static EffectEnvironmentParameters Default => new EffectEnvironmentParameters(ColorBgra.Black, ColorBgra.White, 2, new PdnRegion(new Rectangle(0, 0, 800, 600)), new Surface(800, 600));
        public ColorBgra PrimaryColor { get; }
        public ColorBgra SecondaryColor { get; }
        public float BrushWidth { get; }
        public Surface SourceSurface { get; }
        public Rectangle SelectionBounds => selection.GetBoundsInt();
        public PdnRegion GetSelection(Rectangle bounds) => new PdnRegion(Rectangle.Intersect(selection.GetBoundsInt(), bounds));
        public PdnRegion GetSelectionAsPdnRegion() => selection.Clone();
        public void Dispose() { }
    }

    public abstract class EffectConfigToken : ICloneable
    {
        protected EffectConfigToken() { }
        protected EffectConfigToken(EffectConfigToken from) { }
        public abstract object Clone();
    }
    public sealed class PropertyBasedEffectConfigToken : EffectConfigToken
    {
        public PropertyBasedEffectConfigToken(PropertyCollection p) { Properties = p; }
        public PropertyCollection Properties { get; }
        public Property GetProperty(object name) => Properties[name];
        public T GetProperty<T>(object name) where T : Property => (T)Properties[name];
        public override object Clone() => new PropertyBasedEffectConfigToken(Properties.Clone());
    }

    public abstract class Effect : IDisposable
    {
        protected Effect(string name, Image image) : this(name, image, null, default(EffectOptions)) { }
        protected Effect(string name, Image image, string submenu) : this(name, image, submenu, default(EffectOptions)) { }
        protected Effect(string name, Image image, EffectFlags flags) : this(name, image, null, flags) { }
        protected Effect(string name, Image image, string submenu, EffectFlags flags) : this(name, image, submenu, new EffectOptions { Flags = flags }) { }
        protected Effect(string name, Image image, string submenu, EffectOptions options) { Name = name; Image = image; SubMenuName = submenu; Options = options; }
        public string Name { get; }
        public Image Image { get; }
        public string SubMenuName { get; }
        public EffectOptions Options { get; }
        public EffectFlags EffectFlags => Options.Flags;
        public bool CheckForEffectFlags(EffectFlags f) => (Options.Flags & f) == f;
        public EffectEnvironmentParameters EnvironmentParameters { get; set; }
        public IServiceProvider Services { get; set; }
        public bool IsCancelRequested => false;
        public void SignalCancelRequest() { }
        public void SetRenderInfo(EffectConfigToken token, RenderArgs dst, RenderArgs src) => OnSetRenderInfo(token, dst, src);
        protected virtual void OnSetRenderInfo(EffectConfigToken token, RenderArgs dst, RenderArgs src) { }
        public abstract void Render(EffectConfigToken token, RenderArgs dst, RenderArgs src, Rectangle[] rois, int start, int length);
        public void Dispose() { OnDispose(true); GC.SuppressFinalize(this); }
        protected virtual void OnDispose(bool disposing) { }
    }
    public abstract class Effect<TToken> : Effect where TToken : EffectConfigToken
    {
        protected Effect(string name, Image image) : base(name, image) { }
        protected Effect(string name, Image image, string submenu) : base(name, image, submenu) { }
        protected Effect(string name, Image image, string submenu, EffectFlags flags) : base(name, image, submenu, flags) { }
        protected Effect(string name, Image image, string submenu, EffectOptions options) : base(name, image, submenu, options) { }
        protected TToken Token { get; private set; }
        protected RenderArgs DstArgs { get; private set; }
        protected RenderArgs SrcArgs { get; private set; }
        protected sealed override void OnSetRenderInfo(EffectConfigToken token, RenderArgs dst, RenderArgs src)
        {
            Token = (TToken)token; DstArgs = dst; SrcArgs = src;
            OnSetRenderInfo((TToken)token, dst, src);
        }
        protected virtual void OnSetRenderInfo(TToken token, RenderArgs dst, RenderArgs src) { }
        protected abstract void OnRender(Rectangle[] rois, int start, int length);
        public sealed override void Render(EffectConfigToken token, RenderArgs dst, RenderArgs src, Rectangle[] rois, int start, int length) => OnRender(rois, start, length);
    }

    public abstract class PropertyBasedEffect : Effect<PropertyBasedEffectConfigToken>
    {
        protected PropertyBasedEffect(string name, Image image) : base(name, image) { }
        protected PropertyBasedEffect(string name, Image image, string submenu) : base(name, image, submenu) { }
        protected PropertyBasedEffect(string name, Image image, string submenu, EffectFlags flags) : base(name, image, submenu, flags) { }
        protected PropertyBasedEffect(string name, Image image, string submenu, EffectOptions options) : base(name, image, submenu, options) { }
        protected abstract PropertyCollection OnCreatePropertyCollection();
        public PropertyCollection CreatePropertyCollection() => OnCreatePropertyCollection();
        protected virtual ControlInfo OnCreateConfigUI(PropertyCollection props) => CreateDefaultConfigUI(props);
        internal ControlInfo CreateConfigUI(PropertyCollection props) => OnCreateConfigUI(props);
        protected virtual void OnCustomizeConfigUIWindowProperties(PropertyCollection props) { }
        public static ControlInfo CreateDefaultConfigUI(IEnumerable<Property> props)
        {
            var p = new PanelControlInfo();
            foreach (var q in props) p.AddChildControl(new PropertyControlInfo(q));
            return p;
        }
    }

    /// <summary>paint.net's own blur, which other effects use as a step. The property is named Radius there too.</summary>
    public sealed class GaussianBlurEffect : PropertyBasedEffect
    {
        public enum PropertyNames { Radius }
        double[] weights = { 1 };
        public GaussianBlurEffect() : base("Gaussian Blur", null, SubmenuNames.Blurs, EffectFlags.Configurable) { }
        protected override PropertyCollection OnCreatePropertyCollection() => new PropertyCollection(new Property[] { new Int32Property(PropertyNames.Radius, 2, 0, 200) });
        protected override void OnSetRenderInfo(PropertyBasedEffectConfigToken token, RenderArgs dst, RenderArgs src)
        {
            int r = token.GetProperty<Int32Property>(PropertyNames.Radius).Value;
            // The weights rise and fall evenly, and are applied across and then down.
            weights = Enumerable.Range(-r, 2 * r + 1).Select(i => (double)(r + 1 - Math.Abs(i))).ToArray();
            base.OnSetRenderInfo(token, dst, src);
        }
        protected override void OnRender(Rectangle[] rois, int start, int length)
        {
            Surface src = SrcArgs.Surface, dst = DstArgs.Surface;
            int r = weights.Length / 2;
            for (int k = start; k < start + length; k++)
            {
                var roi = rois[k];
                if (roi.Width < 1 || roi.Height < 1) continue;
                // One row of premultiplied sums for each row that the rectangle needs.
                var rows = new double[roi.Height + 2 * r][];
                for (int j = 0; j < rows.Length; j++)
                {
                    int y = roi.Top + j - r;
                    if (y < 0 || y >= src.Height) continue;
                    var row = rows[j] = new double[roi.Width * 5];
                    for (int x = 0; x < roi.Width; x++)
                        for (int i = Math.Max(-r, -(roi.Left + x)); i <= Math.Min(r, src.Width - 1 - roi.Left - x); i++)
                        {
                            var c = src.GetPointUnchecked(roi.Left + x + i, y);
                            double w = weights[i + r], a = w * c.A;
                            row[x * 5] += a * c.B; row[x * 5 + 1] += a * c.G; row[x * 5 + 2] += a * c.R; row[x * 5 + 3] += a; row[x * 5 + 4] += w;
                        }
                }
                for (int y = 0; y < roi.Height; y++)
                    for (int x = 0; x < roi.Width; x++)
                    {
                        double b = 0, g = 0, d = 0, a = 0, n = 0;
                        for (int i = 0; i <= 2 * r; i++)
                        {
                            var row = rows[y + i];
                            if (row == null) continue;
                            double w = weights[i];
                            b += w * row[x * 5]; g += w * row[x * 5 + 1]; d += w * row[x * 5 + 2]; a += w * row[x * 5 + 3]; n += w * row[x * 5 + 4];
                        }
                        dst[roi.Left + x, roi.Top + y] = a <= 0 ? default : ColorBgra.FromBgraClamped(b / a + 0.5, g / a + 0.5, d / a + 0.5, a / n + 0.5);
                    }
            }
        }
    }
}
