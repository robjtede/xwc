use std::{
    io::{self, Read},
    mem, str,
};

use arrayvec::ArrayVec;
use memchr::memchr_iter;

const BUFFER_SIZE: usize = 64 * 1024;
const MAX_UTF8_LEN: usize = 4;

type PendingUtf8 = ArrayVec<u8, MAX_UTF8_LEN>;

enum Utf8Segment<'a> {
    Valid(&'a str),
    Invalid,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    pub lines: u64,
    pub words: u64,
    pub chars: u64,
    pub bytes: u64,
    pub max_line_length: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CountOptions {
    pub lines: bool,
    pub words: bool,
    pub chars: bool,
    pub max_line_length: bool,
}

#[derive(Debug, Default)]
struct WordState {
    in_word: bool,
    pending_utf8: PendingUtf8,
}

#[derive(Debug, Default)]
struct CharState {
    pending_utf8: PendingUtf8,
}

#[derive(Debug, Default)]
struct LineLengthState {
    pending_utf8: PendingUtf8,
    current_line_length: u64,
}

pub fn count_reader(mut reader: impl Read, options: CountOptions) -> io::Result<Counts> {
    let mut counts = Counts::default();
    let mut buffer = [0; BUFFER_SIZE];
    let mut word_state = WordState::default();
    let mut char_state = CharState::default();
    let mut line_length_state = LineLengthState::default();

    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }

        counts.bytes += read as u64;
        let chunk = buffer
            .get(..read)
            .expect("Read::read cannot report more bytes than the buffer holds");

        if options.lines {
            counts.lines += bytecount_newlines(chunk) as u64;
        }

        if options.words {
            counts.words += count_words(chunk, &mut word_state) as u64;
        }

        if options.chars {
            counts.chars += count_chars(chunk, &mut char_state) as u64;
        }

        if options.max_line_length {
            count_max_line_length(chunk, &mut line_length_state, &mut counts.max_line_length);
        }
    }

    if options.words && !word_state.pending_utf8.is_empty() && !word_state.in_word {
        counts.words += 1;
    }

    if options.chars && !char_state.pending_utf8.is_empty() {
        counts.chars += 1;
    }

    if options.max_line_length {
        if !line_length_state.pending_utf8.is_empty() {
            line_length_state.current_line_length += 1;
        }

        counts.max_line_length = counts
            .max_line_length
            .max(line_length_state.current_line_length);
    }

    Ok(counts)
}

fn bytecount_newlines(buffer: &[u8]) -> usize {
    memchr_iter(b'\n', buffer).count()
}

fn count_chars(buffer: &[u8], state: &mut CharState) -> usize {
    let mut chars = 0;
    let offset = if state.pending_utf8.is_empty() {
        0
    } else {
        let mut pending_utf8 = mem::take(&mut state.pending_utf8);
        let offset = consume_pending_utf8(buffer, &mut pending_utf8, |segment| match segment {
            Utf8Segment::Valid(valid) => {
                chars += valid.chars().count();
            }
            Utf8Segment::Invalid => {
                chars += 1;
            }
        })
        .unwrap_or(buffer.len());
        state.pending_utf8 = pending_utf8;
        offset
    };

    let mut offset = offset;

    while offset < buffer.len() {
        let remaining = buffer
            .get(offset..)
            .expect("offset is guarded by the loop condition");

        match str::from_utf8(remaining) {
            Ok(valid) => {
                chars += valid.chars().count();
                break;
            }
            Err(error) => {
                let valid_end = offset + error.valid_up_to();
                let valid_bytes = buffer
                    .get(offset..valid_end)
                    .expect("valid_up_to returns an in-bounds offset");
                let valid = str::from_utf8(valid_bytes)
                    .expect("valid_up_to must split at a UTF-8 boundary");
                chars += valid.chars().count();
                offset = valid_end;

                if let Some(error_len) = error.error_len() {
                    chars += 1;
                    offset += error_len;
                } else {
                    let pending = buffer
                        .get(offset..)
                        .expect("offset is guarded by the loop condition");
                    state.pending_utf8.extend(pending.iter().copied());
                    break;
                }
            }
        }
    }

    chars
}

fn count_words(buffer: &[u8], state: &mut WordState) -> usize {
    if state.pending_utf8.is_empty() && buffer.is_ascii() {
        return count_words_ascii(buffer, &mut state.in_word);
    }

    let mut words = 0;
    let offset = if state.pending_utf8.is_empty() {
        0
    } else {
        let mut pending_utf8 = mem::take(&mut state.pending_utf8);
        let offset = consume_pending_utf8(buffer, &mut pending_utf8, |segment| match segment {
            Utf8Segment::Valid(valid) => {
                words += count_words_in_str(valid, &mut state.in_word);
            }
            Utf8Segment::Invalid => {
                if !state.in_word {
                    words += 1;
                    state.in_word = true;
                }
            }
        })
        .unwrap_or(buffer.len());
        state.pending_utf8 = pending_utf8;
        offset
    };

    let mut offset = offset;

    while offset < buffer.len() {
        let remaining = buffer
            .get(offset..)
            .expect("offset is guarded by the loop condition");

        match str::from_utf8(remaining) {
            Ok(valid) => {
                words += count_words_in_str(valid, &mut state.in_word);
                break;
            }
            Err(error) => {
                let valid_end = offset + error.valid_up_to();
                let valid_bytes = buffer
                    .get(offset..valid_end)
                    .expect("valid_up_to returns an in-bounds offset");
                let valid = str::from_utf8(valid_bytes)
                    .expect("valid_up_to must split at a UTF-8 boundary");
                words += count_words_in_str(valid, &mut state.in_word);
                offset = valid_end;

                if let Some(error_len) = error.error_len() {
                    if !state.in_word {
                        words += 1;
                        state.in_word = true;
                    }
                    offset += error_len;
                } else {
                    let pending = buffer
                        .get(offset..)
                        .expect("offset is guarded by the loop condition");
                    state.pending_utf8.extend(pending.iter().copied());
                    break;
                }
            }
        }
    }

    words
}

fn count_max_line_length(buffer: &[u8], state: &mut LineLengthState, max_line_length: &mut u64) {
    let offset = if state.pending_utf8.is_empty() {
        0
    } else {
        let mut pending_utf8 = mem::take(&mut state.pending_utf8);
        let offset = consume_pending_utf8(buffer, &mut pending_utf8, |segment| match segment {
            Utf8Segment::Valid(valid) => {
                update_max_line_length(valid, state, max_line_length);
            }
            Utf8Segment::Invalid => {
                state.current_line_length += 1;
            }
        })
        .unwrap_or(buffer.len());
        state.pending_utf8 = pending_utf8;
        offset
    };

    let mut offset = offset;

    while offset < buffer.len() {
        let remaining = buffer
            .get(offset..)
            .expect("offset is guarded by the loop condition");

        match str::from_utf8(remaining) {
            Ok(valid) => {
                update_max_line_length(valid, state, max_line_length);
                break;
            }
            Err(error) => {
                let valid_end = offset + error.valid_up_to();
                let valid_bytes = buffer
                    .get(offset..valid_end)
                    .expect("valid_up_to returns an in-bounds offset");
                let valid = str::from_utf8(valid_bytes)
                    .expect("valid_up_to must split at a UTF-8 boundary");
                update_max_line_length(valid, state, max_line_length);
                offset = valid_end;

                if let Some(error_len) = error.error_len() {
                    state.current_line_length += 1;
                    offset += error_len;
                } else {
                    let pending = buffer
                        .get(offset..)
                        .expect("offset is guarded by the loop condition");
                    state.pending_utf8.extend(pending.iter().copied());
                    break;
                }
            }
        }
    }
}

fn consume_pending_utf8(
    buffer: &[u8],
    pending: &mut PendingUtf8,
    mut consume: impl FnMut(Utf8Segment<'_>),
) -> Option<usize> {
    let mut combined = PendingUtf8::new();
    combined.extend(pending.drain(..));
    let pending_len = combined.len();

    let mut consumed = 0;

    loop {
        match str::from_utf8(&combined) {
            Ok(valid) => {
                consume(Utf8Segment::Valid(valid));
                return Some(combined.len() - pending_len);
            }
            Err(error) if error.error_len().is_some() => {
                let valid_end = error.valid_up_to();
                let invalid_end = valid_end + error.error_len()?;
                if valid_end > 0 {
                    let valid_bytes = combined.get(..valid_end)?;
                    let valid = str::from_utf8(valid_bytes)
                        .expect("valid_up_to must split at a UTF-8 boundary");
                    consume(Utf8Segment::Valid(valid));
                }
                consume(Utf8Segment::Invalid);

                return Some(invalid_end.saturating_sub(pending_len));
            }
            Err(_) if consumed == buffer.len() => {
                pending.extend(combined);
                return None;
            }
            Err(_) if combined.len() == MAX_UTF8_LEN => {
                consume(Utf8Segment::Invalid);
                return Some(combined.len() - pending_len);
            }
            Err(_) => {
                let byte = buffer.get(consumed)?;
                combined.push(*byte);
                consumed += 1;
            }
        }
    }
}

fn update_max_line_length(input: &str, state: &mut LineLengthState, max_line_length: &mut u64) {
    for ch in input.chars() {
        if ch == '\n' {
            *max_line_length = (*max_line_length).max(state.current_line_length);
            state.current_line_length = 0;
        } else {
            state.current_line_length += 1;
        }
    }
}

fn count_words_ascii(buffer: &[u8], in_word: &mut bool) -> usize {
    #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
    {
        // SAFETY: This branch compiles only when NEON is enabled for the target.
        unsafe { count_words_ascii_neon(buffer, in_word) }
    }

    #[cfg(not(all(target_arch = "aarch64", target_feature = "neon")))]
    {
        count_words_ascii_scalar(buffer, in_word)
    }
}

#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
#[target_feature(enable = "neon")]
fn count_words_ascii_neon(buffer: &[u8], in_word: &mut bool) -> usize {
    use std::arch::aarch64::{
        vaddlvq_u8, vbicq_u8, vceqq_u8, vcleq_u8, vdupq_n_u8, vextq_u8, vgetq_lane_u8, vld1q_u8,
        vorrq_u8, vsubq_u8,
    };

    let (chunks, remainder) = buffer.as_chunks::<16>();
    let mut words = 0usize;

    let space = vdupq_n_u8(b' ');
    let nine = vdupq_n_u8(0x09);
    let four = vdupq_n_u8(4);

    // Track whether the previous byte was whitespace (0xFF) or a word byte (0x00).
    let mut prev_ws = vdupq_n_u8(if *in_word { 0x00 } else { 0xFF });

    for block in chunks.chunks(255) {
        let mut acc = vdupq_n_u8(0);

        for chunk in block {
            // SAFETY: `chunk` is a 16-byte array, so its pointer is valid for a 16-byte load.
            let bytes = unsafe { vld1q_u8(chunk.as_ptr()) };

            let is_space = vceqq_u8(bytes, space);
            let is_ctrl_ws = vcleq_u8(vsubq_u8(bytes, nine), four);
            let ws = vorrq_u8(is_space, is_ctrl_ws);

            let shifted_ws = vextq_u8::<15>(prev_ws, ws);
            let starts = vbicq_u8(shifted_ws, ws);

            acc = vsubq_u8(acc, starts);
            prev_ws = ws;
        }

        words += usize::from(vaddlvq_u8(acc));
    }

    *in_word = vgetq_lane_u8::<15>(prev_ws) == 0;

    words + count_words_ascii_scalar(remainder, in_word)
}

fn count_words_ascii_scalar(buffer: &[u8], in_word: &mut bool) -> usize {
    let mut words = 0usize;
    let mut inside = *in_word;

    for &byte in buffer {
        // Match `char::is_whitespace` for ASCII bytes: space (0x20) and 0x09..=0x0D.
        let is_ws = (byte == b' ') | (byte.wrapping_sub(0x09) <= 4);
        let not_ws = !is_ws;

        words += usize::from(not_ws & !inside);
        inside = not_ws;
    }

    *in_word = inside;

    words
}

fn count_words_in_str(input: &str, in_word: &mut bool) -> usize {
    let mut words = 0;

    for ch in input.chars() {
        if ch.is_whitespace() {
            *in_word = false;
        } else if !*in_word {
            words += 1;
            *in_word = true;
        }
    }

    words
}

impl std::ops::AddAssign for Counts {
    fn add_assign(&mut self, rhs: Self) {
        self.lines += rhs.lines;
        self.words += rhs.words;
        self.chars += rhs.chars;
        self.bytes += rhs.bytes;
        self.max_line_length = self.max_line_length.max(rhs.max_line_length);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_newlines_words_chars_and_bytes() {
        let input = "cafe\ncafé\n東京 京都".as_bytes();

        assert_eq!(
            count_reader(
                input,
                CountOptions {
                    lines: true,
                    words: true,
                    chars: true,
                    max_line_length: true
                }
            )
            .unwrap(),
            Counts {
                lines: 2,
                words: 4,
                chars: 15,
                bytes: 24,
                max_line_length: 5
            }
        );
    }

    #[test]
    fn skips_word_counting_when_words_are_not_requested() {
        let input = "cafe\ncafé\n東京 京都".as_bytes();

        assert_eq!(
            count_reader(
                input,
                CountOptions {
                    lines: true,
                    words: false,
                    chars: false,
                    max_line_length: false
                }
            )
            .unwrap(),
            Counts {
                lines: 2,
                words: 0,
                chars: 0,
                bytes: 24,
                max_line_length: 0
            }
        );
    }

    #[test]
    fn skips_line_counting_when_lines_are_not_requested() {
        let input = "one\ntwo\nthree\n".as_bytes();

        assert_eq!(
            count_reader(
                input,
                CountOptions {
                    lines: false,
                    words: false,
                    chars: false,
                    max_line_length: false
                }
            )
            .unwrap(),
            Counts {
                lines: 0,
                words: 0,
                chars: 0,
                bytes: 14,
                max_line_length: 0
            }
        );
    }

    #[test]
    fn counts_max_line_length() {
        let input = "one\nthree\ncafé\n東京 京都".as_bytes();

        assert_eq!(
            count_reader(
                input,
                CountOptions {
                    lines: false,
                    words: false,
                    chars: false,
                    max_line_length: true
                }
            )
            .unwrap(),
            Counts {
                lines: 0,
                words: 0,
                chars: 0,
                bytes: 29,
                max_line_length: 5
            }
        );
    }

    #[test]
    fn counts_max_line_length_across_buffer_boundaries() {
        let mut state = LineLengthState::default();
        let input = "ab\ncafé\n東京 京都".as_bytes();
        let mut max_line_length = 0;

        count_max_line_length(&input[..6], &mut state, &mut max_line_length);
        count_max_line_length(&input[6..], &mut state, &mut max_line_length);
        max_line_length = max_line_length.max(state.current_line_length);

        assert_eq!(max_line_length, 5);
    }

    #[test]
    fn counts_words_across_buffer_boundaries() {
        let mut state = WordState::default();

        assert_eq!(count_words(b"hello", &mut state), 1);
        assert_eq!(count_words(b"world\nagain", &mut state), 1);
        assert_eq!(count_words(b" later", &mut state), 1);
    }

    #[test]
    fn counts_utf8_words_across_buffer_boundaries() {
        let mut state = WordState::default();
        let input = "東京 京都".as_bytes();

        assert_eq!(count_words(&input[..4], &mut state), 1);
        assert_eq!(count_words(&input[4..], &mut state), 1);
    }

    #[test]
    fn counts_utf8_chars_across_buffer_boundaries() {
        let mut state = CharState::default();
        let input = "東京 京都".as_bytes();

        assert_eq!(count_chars(&input[..4], &mut state), 1);
        assert_eq!(count_chars(&input[4..], &mut state), 4);
    }

    #[test]
    fn reprocesses_bytes_after_invalid_pending_utf8_for_chars() {
        let mut state = CharState::default();

        assert_eq!(count_chars(&[0xe2], &mut state), 0);
        assert_eq!(count_chars(b"(a", &mut state), 3);
    }

    #[test]
    fn reprocesses_bytes_after_invalid_pending_utf8_for_words() {
        let mut state = WordState::default();

        assert_eq!(count_words(&[0xe2], &mut state), 0);
        assert_eq!(count_words(b" a", &mut state), 2);
    }

    #[test]
    fn reprocesses_bytes_after_invalid_pending_utf8_for_line_length() {
        let mut state = LineLengthState::default();
        let mut max_line_length = 0;

        count_max_line_length(&[0xe2], &mut state, &mut max_line_length);
        count_max_line_length(b"\nabc", &mut state, &mut max_line_length);

        assert_eq!(max_line_length, 1);
        assert_eq!(state.current_line_length, 3);
    }

    #[test]
    fn counts_ascii_words_with_all_ascii_whitespace_and_large_blocks() {
        let pattern = b"a\tb\nc\x0bd\x0ce\rf g ";
        let input = pattern.repeat(400);
        let mut state = WordState::default();

        assert_eq!(count_words(&input, &mut state), 7 * 400);
        assert!(!state.in_word);
    }

    #[test]
    fn counts_ascii_words_across_simd_and_remainder_boundaries() {
        let input = b"alpha beta gamma delta epsilon zeta";
        let mut state = WordState::default();

        assert_eq!(count_words(&input[..17], &mut state), 3);
        assert_eq!(count_words(&input[17..], &mut state), 3);
        assert!(state.in_word);
    }
}
