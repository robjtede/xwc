use std::{hint::black_box, sync::LazyLock};

use divan::Bencher;
use xwc::{CountOptions, count_reader};

static SMALL_ASCII: &[u8] = b"one two\nthree four\nfive\n";
static MIXED_UTF8: &str = "cafe\ncafé\n東京 京都\nemoji 😀 test\n";
static LARGE_ASCII: LazyLock<Vec<u8>> =
    LazyLock::new(|| "alpha beta gamma delta\n".repeat(16 * 1024).into_bytes());
static LARGE_MIXED_UTF8: LazyLock<Vec<u8>> =
    LazyLock::new(|| MIXED_UTF8.repeat(8 * 1024).into_bytes());
static LARGE_SHORT_LINES: LazyLock<Vec<u8>> =
    LazyLock::new(|| "a\nb\nc\nd\n".repeat(32 * 1024).into_bytes());
static LARGE_LONG_LINE: LazyLock<Vec<u8>> = LazyLock::new(|| vec![b'a'; 256 * 1024]);

const WORDS_EXCLUDED: CountOptions = CountOptions {
    lines: true,
    words: false,
    chars: false,
    max_line_length: false,
};
const WORDS_ONLY: CountOptions = CountOptions {
    lines: false,
    words: true,
    chars: false,
    max_line_length: false,
};
const WORDS_INCLUDED: CountOptions = CountOptions {
    lines: true,
    words: true,
    chars: false,
    max_line_length: false,
};
const CHARS_ONLY: CountOptions = CountOptions {
    lines: false,
    words: false,
    chars: true,
    max_line_length: false,
};
const MAX_LINE_ONLY: CountOptions = CountOptions {
    lines: false,
    words: false,
    chars: false,
    max_line_length: true,
};
const LINES_AND_MAX_LINE: CountOptions = CountOptions {
    lines: true,
    words: false,
    chars: false,
    max_line_length: true,
};
const ALL_COUNTS: CountOptions = CountOptions {
    lines: true,
    words: true,
    chars: true,
    max_line_length: true,
};

#[divan::bench]
fn count_small_ascii(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(SMALL_ASCII), WORDS_EXCLUDED)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_mixed_utf8(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(MIXED_UTF8.as_bytes()), WORDS_EXCLUDED)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_ascii(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_ASCII.as_slice()), WORDS_EXCLUDED)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_small_ascii_with_words(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(SMALL_ASCII), WORDS_INCLUDED)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_mixed_utf8_with_words(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(MIXED_UTF8.as_bytes()), WORDS_INCLUDED)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_ascii_with_words(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_ASCII.as_slice()), WORDS_INCLUDED)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_ascii_words_only(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_ASCII.as_slice()), WORDS_ONLY)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_ascii_chars(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_ASCII.as_slice()), CHARS_ONLY)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_utf8_chars(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_MIXED_UTF8.as_slice()), CHARS_ONLY)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_ascii_max_line_length(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_ASCII.as_slice()), MAX_LINE_ONLY)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_ascii_lines_and_max_line_length(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_ASCII.as_slice()), LINES_AND_MAX_LINE)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_utf8_max_line_length(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_MIXED_UTF8.as_slice()), MAX_LINE_ONLY)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_long_line_max_line_length(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_LONG_LINE.as_slice()), MAX_LINE_ONLY)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_short_lines(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_SHORT_LINES.as_slice()), WORDS_EXCLUDED)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_ascii_all(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_ASCII.as_slice()), ALL_COUNTS)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

#[divan::bench]
fn count_large_utf8_all(bencher: Bencher<'_, '_>) {
    bencher.bench_local(|| {
        black_box(
            count_reader(black_box(LARGE_MIXED_UTF8.as_slice()), ALL_COUNTS)
                .expect("in-memory benchmark input should be readable"),
        )
    });
}

fn main() {
    divan::main();
}
