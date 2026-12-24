//! Whether this machine's CPU runs this build: a build for a newer CPU than the baseline (`-C target-cpu=skylake`, the
//! deployment's) uses its instructions anywhere, and on a CPU without them it would stop on the first with an illegal
//! instruction, mid-tick. The process checks first and refuses to start instead, naming what is missing.

/// The instruction set extensions this build was compiled to use that this CPU lacks; none on another architecture.
pub fn missing() -> Vec<&'static str> {
    let mut out = Vec::new();
    #[cfg(target_arch = "x86_64")]
    {
        macro_rules! needs {
            ($($feature:tt),*) => {
                $(
                    if cfg!(target_feature = $feature) && !std::arch::is_x86_feature_detected!($feature) {
                        out.push($feature);
                    }
                )*
            };
        }
        needs!(
            "sse3",
            "ssse3",
            "sse4.1",
            "sse4.2",
            "popcnt",
            "cmpxchg16b",
            "avx",
            "avx2",
            "bmi1",
            "bmi2",
            "fma",
            "f16c",
            "lzcnt",
            "movbe",
            "xsave",
            "adx",
            "rdrand",
            "rdseed",
            "aes",
            "pclmulqdq",
            "avx512f"
        );
    }
    out
}

/// The line a process that cannot run here prints, or none: it then exits 2, as a config the boot refused does.
pub fn refusal() -> Option<String> {
    let missing = missing();
    (!missing.is_empty()).then(|| {
        format!(
            "this build of fastrsc needs a CPU with {}, which this one lacks: run the build for this machine's CPU \
             (docs/deploy.md, The binaries)",
            missing.join(", ")
        )
    })
}
