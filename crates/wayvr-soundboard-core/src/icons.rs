//! The icons used in the panels. WayVR only ships a handful of built-in icons, so the
//! soundboard brings its own: Material Symbols by Google (Apache License 2.0), drawn white so
//! they read on every WayVR theme. They are written to disk on each scan and referenced with
//! `src_ext`.

/// An icon in the title bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Minus,
    Plus,
    Rescan,
    Reload,
    Stop,
    Settings,
    Close,
    Folder,
    Edit,
}

impl Icon {
    pub const ALL: [Self; 9] = [
        Self::Minus,
        Self::Plus,
        Self::Rescan,
        Self::Reload,
        Self::Stop,
        Self::Settings,
        Self::Close,
        Self::Folder,
        Self::Edit,
    ];

    /// File name inside the icon folder.
    #[must_use]
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Minus => "minus.svg",
            Self::Plus => "plus.svg",
            Self::Rescan => "rescan.svg",
            Self::Reload => "reload.svg",
            Self::Stop => "stop.svg",
            Self::Settings => "settings.svg",
            Self::Close => "close.svg",
            Self::Folder => "folder.svg",
            Self::Edit => "edit.svg",
        }
    }

    /// 24x24 Material Symbols path data.
    fn path(self) -> &'static str {
        match self {
            Self::Minus => "M19 13H5v-2h14v2z",
            Self::Plus => "M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z",
            Self::Rescan => {
                "M17.65 6.35A7.958 7.958 0 0 0 12 4c-4.42 0-7.99 3.58-7.99 8s3.57 8 7.99 8c3.73 0 6.84-2.55 7.73-6h-2.08A5.99 5.99 0 0 1 12 18c-3.31 0-6-2.69-6-6s2.69-6 6-6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z"
            }
            Self::Reload => {
                "M12 6v3l4-4-4-4v3c-4.42 0-8 3.58-8 8 0 1.57.46 3.03 1.24 4.26L6.7 14.8A5.87 5.87 0 0 1 6 12c0-3.31 2.69-6 6-6zm6.76 1.74L17.3 9.2c.44.84.7 1.79.7 2.8 0 3.31-2.69 6-6 6v-3l-4 4 4 4v-3c4.42 0 8-3.58 8-8 0-1.57-.46-3.03-1.24-4.26z"
            }
            Self::Stop => "M6 6h12v12H6z",
            Self::Settings => {
                "M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.488.488 0 0 0-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54a.484.484 0 0 0-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z"
            }
            Self::Close => {
                "M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"
            }
            Self::Folder => {
                "M20 6h-8l-2-2H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2zm0 12H4V8h16v10z"
            }
            Self::Edit => {
                "M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04a.996.996 0 0 0 0-1.41l-2.34-2.34a.996.996 0 0 0-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z"
            }
        }
    }

    /// The complete SVG file.
    #[must_use]
    pub fn svg(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"48\" height=\"48\">\
             <path fill=\"#ffffff\" d=\"{}\"/></svg>\n",
            self.path()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_distinct_valid_svg() -> Result<(), quick_xml::Error> {
        let mut names = std::collections::HashSet::new();
        for icon in Icon::ALL {
            assert!(names.insert(icon.file_name()), "duplicate {icon:?}");
            let svg = icon.svg();
            let mut r = quick_xml::Reader::from_str(&svg);
            while !matches!(r.read_event()?, quick_xml::events::Event::Eof) {}
            assert!(svg.contains("viewBox=\"0 0 24 24\""));
        }
        Ok(())
    }
}
