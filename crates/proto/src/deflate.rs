//! Long messages made smaller before they are sealed (raw deflate, RFC 1951): through a relay a
//! session has 256 kbit/s, and the pages of the journals a window fetches when it connects
//! shrink to a quarter. Each message is deflated on its own: what one holds does not show in the
//! length of the next. A side deflates only for one that says in its
//! [`Hello`](crate::Hello::deflate) that it can read it; the last piece of such a message has the
//! flag [`LAST_DEFLATED`](crate::stream::LAST_DEFLATED).

use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec_with_limit};

use crate::Error;
use crate::stream::MAX_MESSAGE;

/// The shortest message that is deflated, in bytes: shorter ones gain next to nothing.
pub const DEFLATE_FROM: usize = 1024;

/// The effort (0 to 10) of the usual zlib.
const LEVEL: u8 = 6;

/// `plain` deflated; None: it is short, or gets no smaller (a file that is packed already).
pub(crate) fn deflate(plain: &[u8]) -> Option<Vec<u8>> {
    if plain.len() < DEFLATE_FROM {
        return None;
    }
    Some(compress_to_vec(plain, LEVEL)).filter(|d| d.len() < plain.len())
}

/// The message again, of at most [`MAX_MESSAGE`] bytes, however little came.
pub(crate) fn inflate(deflated: &[u8]) -> Result<Vec<u8>, Error> {
    decompress_to_vec_with_limit(deflated, MAX_MESSAGE).map_err(|e| match e.status {
        TINFLStatus::HasMoreOutput => Error::TooLarge(e.output.len()),
        status => Error::Decode(format!("deflate: {status:?}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_messages_get_smaller_and_come_back() {
        let page = "[08:29:07] fm DG1FAZ to DB0ABC ctl I00^ pid=F0(Text)\r".repeat(100);
        let small = deflate(page.as_bytes()).unwrap();
        assert!(small.len() * 4 < page.len(), "{}", small.len());
        assert_eq!(inflate(&small).unwrap(), page.as_bytes());
    }

    #[test]
    fn short_and_packed_messages_stay_as_they_are() {
        assert!(deflate(&[b'a'; DEFLATE_FROM - 1]).is_none());
        assert!(deflate(&[b'a'; DEFLATE_FROM]).is_some());
        let mut noise = vec![0; 5000];
        getrandom::fill(&mut noise).unwrap();
        assert!(deflate(&noise).is_none());
    }

    /// A few kilobytes that would fill the memory end at the limit; the longest message fits.
    #[test]
    fn a_message_does_not_grow_beyond_the_limit() {
        let longest = compress_to_vec(&vec![0; MAX_MESSAGE], LEVEL);
        assert_eq!(inflate(&longest).unwrap().len(), MAX_MESSAGE);
        let bomb = compress_to_vec(&vec![0; MAX_MESSAGE + 1], LEVEL);
        assert!(bomb.len() < 100_000);
        assert!(matches!(inflate(&bomb), Err(Error::TooLarge(_))));
    }

    #[test]
    fn a_damaged_message_is_an_error() {
        let small = deflate(&[b'a'; 5000]).unwrap();
        assert!(matches!(inflate(&small[..small.len() - 1]), Err(Error::Decode(_))));
        assert!(matches!(inflate(&[0xFF; 20]), Err(Error::Decode(_))));
        assert!(matches!(inflate(&[]), Err(Error::Decode(_))));
    }
}
