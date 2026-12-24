//! The process's own figures, where Java reads the JVM's (`Runtime`'s memory, `Thread.activeCount`): what
//! `/proc/self/stat` gives, which the host reads (`host::metrics_endpoint::process_figures`) and a world
//! without a host has none of.

/// What a `/proc/self/stat` line gives of the process; none for a figure the line does not hold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessFigures {
    pub threads: Option<i64>,
    pub resident_bytes: Option<i64>,
    pub virtual_bytes: Option<i64>,
    /// CPU time spent, user and system.
    pub cpu_seconds: Option<f64>,
}

impl ProcessFigures {
    /// The figures of a `stat` line, its clock ticks a second and its page's bytes as the system gives them.
    pub fn of_stat(stat: &str, ticks_per_second: f64, page_bytes: i64) -> ProcessFigures {
        let field = |n: usize| stat_field(stat, n);
        ProcessFigures {
            threads: field(20).map(|v| v as i64),
            resident_bytes: field(24).map(|pages| pages as i64 * page_bytes),
            virtual_bytes: field(23).map(|v| v as i64),
            cpu_seconds: field(14).zip(field(15)).map(|(user, system)| (user + system) / ticks_per_second),
        }
    }
}

/// The `n`th field of a `stat` line, counted from 1 as proc(5) counts them; none where it is missing or no number.
/// The second field, the command's name, may hold spaces and parentheses: the fields are counted from the third,
/// after its last `)`.
pub fn stat_field(stat: &str, n: usize) -> Option<f64> {
    let after = &stat[stat.rfind(')')? + 1..];
    after.split_whitespace().nth(n.checked_sub(3)?)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAT: &str = "4242 (a (b) c) S 1 4242 4242 0 -1 4194560 900 0 0 0 250 50 0 0 20 0 17 0 12345 \
                        1073741824 2048 18446744073709551615 0 0 0 0 0 0 0 0 0 0 0 17 3 0 0 0 0 0";

    #[test]
    fn a_stat_line_gives_the_threads_memory_and_cpu_time() {
        let f = ProcessFigures::of_stat(STAT, 100.0, 4096);
        assert_eq!(Some(17), f.threads);
        assert_eq!(Some(2048 * 4096), f.resident_bytes);
        assert_eq!(Some(1_073_741_824), f.virtual_bytes);
        assert_eq!(Some(3.0), f.cpu_seconds);
        assert_eq!(Some(12345.0), stat_field(STAT, 22));
    }

    #[test]
    fn a_line_without_the_fields_gives_none() {
        assert_eq!(ProcessFigures::default(), ProcessFigures::of_stat("", 100.0, 4096));
        assert_eq!(ProcessFigures::default(), ProcessFigures::of_stat("1 (x) S", 100.0, 4096));
        assert_eq!(None, stat_field(STAT, 2));
    }
}
