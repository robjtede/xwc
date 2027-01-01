use std::thread;

const DEFAULT_PARALLEL_FILE_THRESHOLD: usize = 3;
const DEFAULT_SINGLE_FILE_MAX_WORKERS: usize = 8;

pub const PARALLEL_SINGLE_FILE_THRESHOLD: u64 = 4 * 1024 * 1024;

pub fn worker_count(paths: &[String], jobs: Option<usize>) -> Option<usize> {
    if paths.len() <= 1 || paths.iter().any(|path| path == "-") || jobs == Some(1) {
        return None;
    }

    if jobs.is_none() && paths.len() <= DEFAULT_PARALLEL_FILE_THRESHOLD {
        return None;
    }

    Some(
        jobs.or_else(|| thread::available_parallelism().map(usize::from).ok())
            .unwrap_or(1)
            .min(paths.len()),
    )
}

pub fn single_file_worker_count(file_len: u64, jobs: Option<usize>) -> Option<usize> {
    if file_len < PARALLEL_SINGLE_FILE_THRESHOLD || jobs == Some(1) {
        return None;
    }

    let workers = match jobs {
        Some(jobs) => jobs,
        None => thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1)
            .min(DEFAULT_SINGLE_FILE_MAX_WORKERS),
    };

    (workers > 1).then_some(workers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_serial_until_parallel_file_threshold() {
        let paths = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];

        assert_eq!(worker_count(&paths, None), None);
    }

    #[test]
    fn defaults_to_parallel_after_parallel_file_threshold() {
        let paths = vec![
            "a".to_owned(),
            "b".to_owned(),
            "c".to_owned(),
            "d".to_owned(),
        ];

        assert!(worker_count(&paths, None).is_some());
    }

    #[test]
    fn explicit_jobs_overrides_parallel_file_threshold() {
        let paths = vec!["a".to_owned(), "b".to_owned()];

        assert_eq!(worker_count(&paths, Some(2)), Some(2));
    }

    #[test]
    fn single_file_stays_serial_below_threshold_or_with_one_job() {
        assert_eq!(
            single_file_worker_count(PARALLEL_SINGLE_FILE_THRESHOLD - 1, None),
            None
        );
        assert_eq!(
            single_file_worker_count(PARALLEL_SINGLE_FILE_THRESHOLD, Some(1)),
            None
        );
    }

    #[test]
    fn single_file_uses_explicit_jobs_at_threshold() {
        assert_eq!(
            single_file_worker_count(PARALLEL_SINGLE_FILE_THRESHOLD, Some(4)),
            Some(4)
        );
    }
}
