use std::str::FromStr;

use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link(Url);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("{text:?} is not a web address")]
    NotAUrl {
        text: String,
        #[source]
        source: url::ParseError,
    },
    #[error("{text:?} is a {scheme} address, and only http and https addresses open in a browser")]
    NotWeb { text: String, scheme: String },
}

impl Link {
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl FromStr for Link {
    type Err = LinkError;

    fn from_str(text: &str) -> Result<Self, LinkError> {
        let url = Url::parse(text).map_err(|source| LinkError::NotAUrl {
            text: text.to_owned(),
            source,
        })?;
        match url.scheme() {
            "http" | "https" => Ok(Self(url)),
            scheme => Err(LinkError::NotWeb {
                text: text.to_owned(),
                scheme: scheme.to_owned(),
            }),
        }
    }
}
