fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../bloodyrar-blood/packaging/windows/Assets/bloodyrar.ico");
        res.set("ProductName", "BloodyRAR");
        res.set("FileDescription", "BloodyRAR — Archiveur natif GPU Dracula");
        res.set("CompanyName", "t12lve / BloodyRAR");
        res.set("OriginalFilename", "BloodyRAR.exe");
        res.set("InternalName", "BloodyRAR");
        res.set("LegalCopyright", "Copyright (c) 2026 t12lve (MIT)");
        res.set_manifest(
            r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity version="2.0.0.0" processorArchitecture="*" name="BloodyRAR.Desktop" type="win32"/>
  <description>BloodyRAR Native GPU Archiver</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>
"#,
        );
        res.compile().expect("Failed to compile Windows resources");
    }
}
