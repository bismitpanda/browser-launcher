use std::fmt::Write as _;

use browser_launcher_core::identity::{PRODUCT, WINDOWS_CLIENT};

use crate::formats::msix::xml::escaped;
use crate::launcher::SUMMARY;

pub const OLDEST_WINDOWS: &str = "10.0.17763.0";
const URL_SCHEMES: [&str; 2] = ["http", "https"];

pub struct Manifest<'a> {
    pub name: &'a str,
    pub publisher: &'a str,
    pub publisher_display_name: &'a str,
    pub version: &'a str,
    pub architecture: &'a str,
    pub program: &'a str,
    pub cli_program: &'a str,
    pub store_logo: &'a str,
    pub square_150_logo: &'a str,
    pub square_44_logo: &'a str,
}

fn windows_path(path: &str) -> String {
    escaped(&path.replace('/', "\\"))
}

#[must_use]
pub fn manifest(fields: &Manifest<'_>) -> String {
    let protocols = URL_SCHEMES.iter().fold(String::new(), |mut text, scheme| {
        let _ = write!(
            text,
            "        <uap3:Extension Category=\"windows.protocol\">\n          \
             <uap3:Protocol Name=\"{scheme}\" Parameters=\"&quot;%1&quot;\"/>\n        \
             </uap3:Extension>\n"
        );
        text
    });
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
<Package xmlns=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10\" \
xmlns:uap=\"http://schemas.microsoft.com/appx/manifest/uap/windows10\" \
xmlns:uap3=\"http://schemas.microsoft.com/appx/manifest/uap/windows10/3\" \
xmlns:desktop=\"http://schemas.microsoft.com/appx/manifest/desktop/windows10\" \
xmlns:rescap=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities\" \
IgnorableNamespaces=\"uap uap3 desktop rescap\">
  <Identity Name=\"{name}\" Version=\"{version}\" Publisher=\"{publisher}\" ProcessorArchitecture=\"{architecture}\"/>
  <Properties>
    <DisplayName>{product}</DisplayName>
    <PublisherDisplayName>{publisher_display_name}</PublisherDisplayName>
    <Description>{summary}</Description>
    <Logo>{store_logo}</Logo>
  </Properties>
  <Resources>
    <Resource Language=\"en-us\"/>
  </Resources>
  <Dependencies>
    <TargetDeviceFamily Name=\"Windows.Desktop\" MinVersion=\"{OLDEST_WINDOWS}\" MaxVersionTested=\"{OLDEST_WINDOWS}\"/>
  </Dependencies>
  <Capabilities>
    <rescap:Capability Name=\"runFullTrust\"/>
  </Capabilities>
  <Applications>
    <Application Id=\"{application}\" Executable=\"{program}\" EntryPoint=\"Windows.FullTrustApplication\">
      <uap:VisualElements DisplayName=\"{product}\" Description=\"{summary}\" BackgroundColor=\"transparent\" \
Square150x150Logo=\"{square_150}\" Square44x44Logo=\"{square_44}\"/>
      <Extensions>
{protocols}        <uap3:Extension Category=\"windows.appExecutionAlias\" Executable=\"{cli_program}\" EntryPoint=\"Windows.FullTrustApplication\">
          <uap3:AppExecutionAlias>
            <desktop:ExecutionAlias Alias=\"{cli_program}\"/>
          </uap3:AppExecutionAlias>
        </uap3:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>
",
        name = escaped(fields.name),
        version = escaped(fields.version),
        publisher = escaped(fields.publisher),
        architecture = escaped(fields.architecture),
        product = escaped(PRODUCT),
        publisher_display_name = escaped(fields.publisher_display_name),
        summary = escaped(SUMMARY),
        store_logo = windows_path(fields.store_logo),
        application = escaped(WINDOWS_CLIENT),
        program = escaped(fields.program),
        cli_program = escaped(fields.cli_program),
        square_150 = windows_path(fields.square_150_logo),
        square_44 = windows_path(fields.square_44_logo),
    )
}

#[must_use]
pub fn content_type(name: &str) -> &'static str {
    let file = name.rsplit('/').next().unwrap_or(name);
    match file
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .as_deref()
    {
        Some("exe") => "application/x-msdownload",
        Some("png") => "image/png",
        Some("txt") => "text/plain",
        Some("xml") => "application/vnd.ms-appx.manifest+xml",
        _ => "application/octet-stream",
    }
}

#[must_use]
pub fn content_types(names: &[&str], block_map: &str) -> String {
    let mut defaults: Vec<(String, &str)> = Vec::new();
    let mut overrides: Vec<(String, &str)> = Vec::new();
    for name in names {
        let file = name.rsplit('/').next().unwrap_or(name);
        match file.rsplit_once('.') {
            Some((_, extension)) => {
                let lower = extension.to_ascii_lowercase();
                if !defaults
                    .iter()
                    .any(|(known, _)| known.to_ascii_lowercase() == lower)
                {
                    defaults.push((extension.to_owned(), content_type(name)));
                }
            }
            _ => overrides.push((format!("/{name}"), content_type(name))),
        }
    }
    overrides.push((
        format!("/{block_map}"),
        "application/vnd.ms-appx.blockmap+xml",
    ));
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
    );
    for (extension, kind) in defaults {
        let _ = write!(
            text,
            "<Default ContentType=\"{kind}\" Extension=\"{}\"/>",
            escaped(&extension)
        );
    }
    for (part, kind) in overrides {
        let _ = write!(
            text,
            "<Override ContentType=\"{kind}\" PartName=\"{}\"/>",
            escaped(&part)
        );
    }
    text.push_str("</Types>");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Manifest<'static> {
        Manifest {
            name: "Kestrel.Launcher",
            publisher: "CN=Kestrel & Sons, O=\"Kestrel, Ltd\"",
            publisher_display_name: "Kestrel <Works>",
            version: "4.5.6.0",
            architecture: "arm64",
            program: "kestrel.exe",
            cli_program: "kcli.exe",
            store_logo: "Assets/logo-64.png",
            square_150_logo: "Assets/logo-256.png",
            square_44_logo: "Assets/logo-48.png",
        }
    }

    #[test]
    fn the_manifest_registers_web_links_and_the_command_line_alias_under_the_identity_given() {
        assert_eq!(
            manifest(&fields()),
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
<Package xmlns=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10\" \
xmlns:uap=\"http://schemas.microsoft.com/appx/manifest/uap/windows10\" \
xmlns:uap3=\"http://schemas.microsoft.com/appx/manifest/uap/windows10/3\" \
xmlns:desktop=\"http://schemas.microsoft.com/appx/manifest/desktop/windows10\" \
xmlns:rescap=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities\" \
IgnorableNamespaces=\"uap uap3 desktop rescap\">
  <Identity Name=\"Kestrel.Launcher\" Version=\"4.5.6.0\" \
Publisher=\"CN=Kestrel &amp; Sons, O=&quot;Kestrel, Ltd&quot;\" ProcessorArchitecture=\"arm64\"/>
  <Properties>
    <DisplayName>Browser Launcher</DisplayName>
    <PublisherDisplayName>Kestrel &lt;Works&gt;</PublisherDisplayName>
    <Description>Choose the browser profile a link opens in</Description>
    <Logo>Assets\\logo-64.png</Logo>
  </Properties>
  <Resources>
    <Resource Language=\"en-us\"/>
  </Resources>
  <Dependencies>
    <TargetDeviceFamily Name=\"Windows.Desktop\" MinVersion=\"10.0.17763.0\" MaxVersionTested=\"10.0.17763.0\"/>
  </Dependencies>
  <Capabilities>
    <rescap:Capability Name=\"runFullTrust\"/>
  </Capabilities>
  <Applications>
    <Application Id=\"BrowserLauncher\" Executable=\"kestrel.exe\" EntryPoint=\"Windows.FullTrustApplication\">
      <uap:VisualElements DisplayName=\"Browser Launcher\" Description=\"Choose the browser profile a link opens in\" \
BackgroundColor=\"transparent\" Square150x150Logo=\"Assets\\logo-256.png\" Square44x44Logo=\"Assets\\logo-48.png\"/>
      <Extensions>
        <uap3:Extension Category=\"windows.protocol\">
          <uap3:Protocol Name=\"http\" Parameters=\"&quot;%1&quot;\"/>
        </uap3:Extension>
        <uap3:Extension Category=\"windows.protocol\">
          <uap3:Protocol Name=\"https\" Parameters=\"&quot;%1&quot;\"/>
        </uap3:Extension>
        <uap3:Extension Category=\"windows.appExecutionAlias\" Executable=\"kcli.exe\" EntryPoint=\"Windows.FullTrustApplication\">
          <uap3:AppExecutionAlias>
            <desktop:ExecutionAlias Alias=\"kcli.exe\"/>
          </uap3:AppExecutionAlias>
        </uap3:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>
"
        );
    }

    #[test]
    fn content_types_give_each_extension_once_and_a_file_without_one_by_its_part_name() {
        assert_eq!(
            content_types(
                &[
                    "kestrel.exe",
                    "kcli.EXE",
                    "LICENSE",
                    "NOTES.txt",
                    "Assets/logo-48.png",
                    "AppxManifest.xml"
                ],
                "AppxBlockMap.xml"
            ),
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default ContentType=\"application/x-msdownload\" Extension=\"exe\"/>\
             <Default ContentType=\"text/plain\" Extension=\"txt\"/>\
             <Default ContentType=\"image/png\" Extension=\"png\"/>\
             <Default ContentType=\"application/vnd.ms-appx.manifest+xml\" Extension=\"xml\"/>\
             <Override ContentType=\"application/octet-stream\" PartName=\"/LICENSE\"/>\
             <Override ContentType=\"application/vnd.ms-appx.blockmap+xml\" PartName=\"/AppxBlockMap.xml\"/>\
             </Types>"
        );
    }
}
