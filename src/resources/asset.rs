use crate::migration::generated_path;
use crate::uv::UvRect;
use std::borrow::Cow;

const RUNTIME_RESERVED_ROOTS: &[&str] = &[
    "assets",
    "scene",
    "dict",
    "asset_dictionary",
    "data",
    "formation",
    "gacha",
    "quest",
    "master_data",
    "fallback_assets",
    ".versions",
];
const GENERATION_DIRECTORY: &str = "dict/generations/";
pub const RUNTIME_DICTIONARY_EXTENSIONS: [&str; 6] =
    ["png", "jpg", "hca", "usm", "plist", "exportjson"];

/// Folds ASCII case in the filename of an already checked relative path.
/// Directory spelling is significant in dictionary lookups.
pub fn dictionary_path_key(relative: &str) -> Cow<'_, str> {
    let start = relative.rfind('/').map_or(0, |index| index + 1);
    if relative[start..]
        .bytes()
        .any(|byte| byte.is_ascii_uppercase())
    {
        let mut key = relative.to_owned();
        key[start..].make_ascii_lowercase();
        Cow::Owned(key)
    } else {
        Cow::Borrowed(relative)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathUse {
    Runtime,
    Authoring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathError {
    Prefix,
    InvalidSegment,
    Generated,
    Reserved,
    Format,
    SpriteName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetPath<'a>(&'a str);

impl<'a> AssetPath<'a> {
    pub fn new(path: &'a str, usage: PathUse) -> Result<Self, PathError> {
        let relative = path.strip_prefix("./assets/").ok_or(PathError::Prefix)?;
        if relative.contains(['\\', '?', '#', ':', '%'])
            || relative.chars().any(char::is_control)
            || relative
                .split('/')
                .any(|segment| matches!(segment, "" | "." | ".."))
        {
            return Err(PathError::InvalidSegment);
        }
        if generated_path(relative) {
            return Err(PathError::Generated);
        }
        let root = relative.split('/').next().unwrap_or_default();
        let reserved = match usage {
            PathUse::Runtime => RUNTIME_RESERVED_ROOTS
                .iter()
                .any(|value| root.eq_ignore_ascii_case(value)),
            PathUse::Authoring => {
                root.eq_ignore_ascii_case("assets")
                    || root.eq_ignore_ascii_case(".versions")
                    || relative.eq_ignore_ascii_case("dict/active.json")
                    || relative
                        .get(..GENERATION_DIRECTORY.len())
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(GENERATION_DIRECTORY))
            }
        };
        if reserved {
            return Err(PathError::Reserved);
        }
        Ok(Self(relative))
    }

    pub fn relative(self) -> &'a str {
        self.0
    }

    pub fn key(self) -> Cow<'a, str> {
        dictionary_path_key(self.0)
    }

    pub fn extension(self) -> Option<&'a str> {
        let filename = self.0.rsplit('/').next()?;
        let (stem, extension) = filename.rsplit_once('.')?;
        (!stem.is_empty() && !extension.is_empty()).then_some(extension)
    }

    pub fn is_one_of(self, extensions: &[&str]) -> bool {
        self.extension().is_some_and(|extension| {
            extensions
                .iter()
                .any(|value| extension.eq_ignore_ascii_case(value))
        })
    }

    pub fn runtime_dictionary(self) -> bool {
        self.is_one_of(&RUNTIME_DICTIONARY_EXTENSIONS)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureStorage {
    Embedded,
    External,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageSource<'a> {
    File {
        path: AssetPath<'a>,
        uv: Option<UvRect>,
    },
    PlistSprite {
        path: AssetPath<'a>,
        sprite: &'a str,
        texture: Option<TextureStorage>,
    },
}

impl PathUse {
    pub(crate) fn image_extensions(self) -> &'static [&'static str] {
        match self {
            Self::Runtime => &["png", "jpg"],
            Self::Authoring => &["png", "webp", "jpg", "jpeg"],
        }
    }
}

impl<'a> ImageSource<'a> {
    pub fn file(
        path: AssetPath<'a>,
        uv: Option<UvRect>,
        usage: PathUse,
    ) -> Result<Self, PathError> {
        path.is_one_of(usage.image_extensions())
            .then_some(Self::File { path, uv })
            .ok_or(PathError::Format)
    }

    pub fn plist(
        path: AssetPath<'a>,
        sprite: &'a str,
        texture: Option<TextureStorage>,
    ) -> Result<Self, PathError> {
        if !path.is_one_of(&["plist"]) {
            return Err(PathError::Format);
        }
        if sprite.is_empty() || sprite.chars().any(char::is_control) {
            return Err(PathError::SpriteName);
        }
        Ok(Self::PlistSprite {
            path,
            sprite,
            texture,
        })
    }

    pub fn dependency(self) -> AssetPath<'a> {
        match self {
            Self::File { path, .. } | Self::PlistSprite { path, .. } => path,
        }
    }
}
