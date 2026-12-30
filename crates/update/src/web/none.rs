//! In a browser the program is the website's: nothing to look for or to download.

use std::time::Duration;

pub type Take<'a> = dyn FnMut(&[u8], Option<u64>) -> Result<(), String> + 'a;

pub struct Web;

const NONE: &str = "not in a browser";

impl Web {
    pub fn new(_timeout: Duration) -> Web {
        Web
    }

    pub fn latest(&self, _url: &str) -> Result<String, String> {
        Err(NONE.into())
    }

    pub fn text(&self, _url: &str) -> Result<String, String> {
        Err(NONE.into())
    }

    pub fn read(&self, _url: &str, _take: &mut Take) -> Result<(), String> {
        Err(NONE.into())
    }
}
