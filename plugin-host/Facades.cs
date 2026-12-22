// Plugins name the assemblies of paint.net, such as PaintDotNet.Core. We have none of those files.
// Instead, each name gets an empty assembly, made here, that forwards every type to this program's own.
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;
using System.Reflection.PortableExecutable;

namespace PaintCraft
{
    static class Facades
    {
        public static bool Covers(string name) =>
            name.StartsWith("PaintDotNet.", StringComparison.Ordinal) || name == "PaintDotNet" ||
            name == "System.Drawing.Common" || name == "System.Windows.Forms";

        public static MemoryStream Make(AssemblyName wanted)
        {
            var self = typeof(Facades).Assembly;
            var m = new MetadataBuilder();
            m.AddModule(0, m.GetOrAddString(wanted.Name + ".dll"), m.GetOrAddGuid(Guid.NewGuid()), default, default);
            m.AddAssembly(m.GetOrAddString(wanted.Name), wanted.Version ?? new Version(1, 0), default, default, default, AssemblyHashAlgorithm.None);
            m.AddTypeDefinition(default, default, m.GetOrAddString("<Module>"), default, MetadataTokens.FieldDefinitionHandle(1), MetadataTokens.MethodDefinitionHandle(1));
            var to = m.AddAssemblyReference(m.GetOrAddString(self.GetName().Name), self.GetName().Version, default, default, default, default);
            const TypeAttributes Forwarder = (TypeAttributes)0x00200000;
            foreach (var t in self.GetTypes().Where(t => t.IsPublic && t.Namespace != "PaintCraft"))
            {
                var parent = m.AddExportedType(Forwarder, m.GetOrAddString(t.Namespace), m.GetOrAddString(t.Name), to, 0);
                Nested(m, t, parent);
            }
            var pe = new ManagedPEBuilder(new PEHeaderBuilder(imageCharacteristics: Characteristics.Dll), new MetadataRootBuilder(m), new BlobBuilder());
            var blob = new BlobBuilder();
            pe.Serialize(blob);
            var s = new MemoryStream();
            blob.WriteContentTo(s);
            s.Position = 0;
            return s;
        }

        static void Nested(MetadataBuilder m, Type t, ExportedTypeHandle parent)
        {
            foreach (var n in t.GetNestedTypes())
                Nested(m, n, m.AddExportedType(TypeAttributes.NestedPublic, default, m.GetOrAddString(n.Name), parent, 0));
        }
    }
}
