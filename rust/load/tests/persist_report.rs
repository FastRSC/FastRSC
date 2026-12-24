//! `PersistReport`'s text from a bench's files without a flight recording: the stretches' table, the window's
//! database counters, the statements, the sampled sessions and the shutdown's timeline.

use fastrsc_load::persist_report;
use std::path::PathBuf;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("fastrsc-persist-report-{}-{name}", std::process::id()));
        if d.exists() {
            std::fs::remove_dir_all(&d).expect("an old test directory removed");
        }
        std::fs::create_dir_all(&d).expect("a test directory");
        Dir(d)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).expect("a test file");
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn files(d: &Dir) {
    d.write("phases.tsv", "idle\t1000\t21000\nwindow\t21000\t31000\nshutdown\t31000\t32000\n");
    d.write(
        "db-snapshots.tsv",
        "window.from\tpg.db.xact_commit\t100\n\
         window.from\tdb.cpu\t50\n\
         window.from\tproc.walwriter.write_bytes\t1000\n\
         window.to\tpg.db.xact_commit\t300\n\
         window.to\tdb.cpu\t250\n\
         window.to\tserver.cpu\t400\n\
         window.to\tserver.rss_kb\t2048000\n\
         window.to\tproc.walwriter.write_bytes\t5000\n\
         window.to\tproc.checkpointer.write_bytes\t800\n\
         shutdown.from\tpg.db.xact_commit\t300\n\
         shutdown.to\tpg.db.xact_commit\t350\n",
    );
    d.write("logins.tsv", "22000\t5000000\n23000\t15000000\n40000\t1000000\n");
    d.write("statements.tsv", "10\t25.5\t30\t4096\t1\t2\t3\t4\tSELECT a | b\n");
    d.write("waits.tsv", "active -:-\t3\nidle Client:ClientRead\t12\nsamples\t20\n");
    d.write("shutdown.tsv", "saved_after\t2001\t9500\nexited\t10250\n0\t300\t250\t0\n250\t300\t260\t100\n500\t320\t270\t200\n750\t350\t300\t400\n");
}

const EMPTY_ROW: &str = " 0 |  |  |  |  |  |  |  | 0 |  | 0 |  | 0 |  | 0 |  |  |  | 0 |  |  |  |\n";

#[test]
fn a_deployment_run_without_a_recording() {
    let d = Dir::new("deployment");
    files(&d);
    let mut want = String::new();
    want.push_str("# Persistence bench: fastrsc on Postgres\n\n");
    want.push_str(
        "| Stretch | Seconds | Saves | Saves/s | Save p50 | p99 | max | Round trips/save | Saves/tx | Tx p50 | Tx p99 | Loads \
         | Load p99 | Login reads | Login read p99 | Claims | Claim p99 | Logins (client) | Login p50 | p99 | max | Ticks \
         | Tick mean | p99 | max |\n",
    );
    want.push_str(
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    want.push_str(&format!("| idle | 20 |{}", EMPTY_ROW.replacen(" 0 |", " 0 | 0.00 |", 1)));
    want.push_str(
        "| window | 10 | 0 | 0.00 |  |  |  |  |  |  |  | 0 |  | 0 |  | 0 |  | 2 | 5.00 ms | 15.00 ms | 15.00 ms | 0 |  |  |  |\n",
    );
    want.push_str(&format!("| shutdown | 1 |{}", EMPTY_ROW.replacen(" 0 |", " 0 | 0.00 |", 1)));
    want.push_str(
        "\n## window: round trips by thread\n\n| Thread | Round trips | per s | Time in them | share of wall |\n|---|---|---|---|---|\n",
    );
    want.push_str(
        "\nThe tick blocked on the database (round trips on the game thread, and on the event threads the tick awaits): 0 round \
         trips, 0.000 s in all, 0.00 ms per tick on average over 0 ticks, 0.00 ms in the worst tick\n",
    );
    want.push_str("\n## window: the database\n\n| Counter | Total | per s | per save |\n|---|---|---|---|\n");
    want.push_str("| pg.db.xact_commit | 200 | 20.0 |  |\n");
    want.push_str("| proc.checkpointer.write_bytes | 800 | 80.0 |  |\n");
    want.push_str("| proc.walwriter.write_bytes | 4000 | 400.0 |  |\n");
    want.push_str("| database CPU | 2.00 s | 0.200 cores |  ms |\n");
    want.push_str("| server CPU | 4.00 s | 0.400 cores | |\n");
    want.push_str("| server RSS | 2000 MB | | |\n");
    want.push_str(
        "\n## window: pg_stat_statements, by total time\n\n| Calls | Total ms | Mean ms | Rows | WAL bytes | Dirtied | Query \
         |\n|---|---|---|---|---|---|---|\n",
    );
    want.push_str("| 10 | 25.5 | 2.550 | 30 | 4096 | 3 | `SELECT a \\| b` |\n");
    want.push_str(
        "\n## The database's sessions, sampled every 200 ms over the run\n\n| State | Samples |\n|---|---|\n",
    );
    want.push_str("| samples | 20 |\n| idle Client:ClientRead | 12 |\n| active -:- | 3 |\n");
    want.push_str("\n## Shutdown\n\n");
    want.push_str("- the stop at +0 (SIGTERM)\n");
    want.push_str("- commits first seen moving at +500 ms, last at +750 ms\n");
    want.push_str("- the server exited at +10250 ms\n");
    want.push_str("- 2001 sessions saved, the last at +9500 ms\n");
    want.push_str("- saves in the recording after the stop: 0, p50 , p99 \n");
    want.push_str("- database CPU over the shutdown: 0.50 s; bytes written 400\n");
    want.push_str("- pg.db.xact_commit: 50\n");
    want.push_str("\nGC pauses over the run: 0, max 0.000 ms\n");
    assert_eq!(persist_report::run(&d.0).expect("a report"), want);
}

#[test]
fn a_reference_run_reads_mariadb_counters() {
    let d = Dir::new("reference");
    std::fs::create_dir_all(d.0.join("refroot")).expect("refroot");
    d.write("phases.tsv", "shutdown\t1000\t3000\n");
    d.write("db-snapshots.tsv", "shutdown.from\tmy.Com_commit\t7\nshutdown.from\tpg.db.xact_commit\t1\nshutdown.to\tmy.Com_commit\t19\nshutdown.to\tpg.db.xact_commit\t9\n");
    d.write("shutdown.tsv", "exited\t-1\n0\t5\t10\t20\n");
    let r = persist_report::run(&d.0).expect("a report");
    assert!(r.starts_with("# Persistence bench: reference on MariaDB\n\n"), "{r}");
    assert!(r.contains("- the stop at +0 (`::shutdown 30`: a 30 s countdown first)\n"), "{r}");
    assert!(
        r.contains("- commits first seen moving at +-1 ms, last at +-1 ms\n- the server exited at +-1 ms\n"),
        "{r}"
    );
    assert!(
        r.contains("- database CPU over the shutdown: 0.00 s; bytes written 0\n- my.Com_commit: 12\n\nGC pauses"),
        "{r}"
    );
    assert!(!r.contains("pg.db.xact_commit"), "{r}");
}

#[test]
fn bad_numbers_fail_the_report() {
    let d = Dir::new("bad");
    d.write("phases.tsv", "idle\tsoon\t2\n");
    d.write("db-snapshots.tsv", "");
    assert!(persist_report::run(&d.0).is_err());
}
