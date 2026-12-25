//! Return addresses to functions, files and lines. The process's loaded objects (the executable and its shared
//! libraries, each with the bias it was loaded at and the address ranges of its segments) are listed once, as text a
//! chunk carries, so a recording or a stack dump is symbolized in the process or offline from the same binary. Each
//! object's debug information is read the first time an address in it is asked for, on the asking thread: the
//! executable's takes a fraction of a second from the page cache and many seconds from a cold disk.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// One loaded object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub path: PathBuf,
    /// Added to the object's own addresses where it is loaded.
    pub bias: u64,
    /// Its loaded segments, as runtime addresses.
    pub ranges: Vec<(u64, u64)>,
    /// Its GNU build id, hex; empty where it has none.
    pub build_id: String,
}

/// The process's objects as text: a line each, `bias path build-id lo-hi,lo-hi…`, tab-separated, hex numbers.
pub fn modules_text() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        loaded()
            .iter()
            .map(|m| {
                let ranges: Vec<String> = m.ranges.iter().map(|(a, b)| format!("{a:x}-{b:x}")).collect();
                format!("{:x}\t{}\t{}\t{}\n", m.bias, m.path.display(), m.build_id, ranges.join(","))
            })
            .collect()
    })
}

/// [`modules_text`] read back.
pub fn parse_modules(text: &str) -> Vec<Module> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() != 4 {
                return None;
            }
            let ranges = f[3]
                .split(',')
                .filter_map(|r| {
                    let (a, b) = r.split_once('-')?;
                    Some((u64::from_str_radix(a, 16).ok()?, u64::from_str_radix(b, 16).ok()?))
                })
                .collect();
            Some(Module {
                bias: u64::from_str_radix(f[0], 16).ok()?,
                path: PathBuf::from(f[1]),
                build_id: f[2].to_string(),
                ranges,
            })
        })
        .collect()
}

/// The objects loaded now, the executable first.
pub fn loaded() -> Vec<Module> {
    let mut out: Vec<Module> = Vec::new();
    unsafe extern "C" fn each(
        info: *mut libc::dl_phdr_info,
        _size: libc::size_t,
        data: *mut libc::c_void,
    ) -> libc::c_int {
        // SAFETY: dl_iterate_phdr hands a valid info for the call; data is the Vec passed below.
        unsafe {
            let out = &mut *data.cast::<Vec<Module>>();
            let info = &*info;
            let name = if info.dlpi_name.is_null() {
                String::new()
            } else {
                std::ffi::CStr::from_ptr(info.dlpi_name).to_string_lossy().into_owned()
            };
            let path = if name.is_empty() {
                if !out.is_empty() {
                    return 0;
                }
                std::fs::read_link("/proc/self/exe").unwrap_or_default()
            } else {
                PathBuf::from(name)
            };
            let bias = info.dlpi_addr;
            let mut ranges = Vec::new();
            let mut build_id = String::new();
            for i in 0..info.dlpi_phnum as usize {
                let ph = &*info.dlpi_phdr.add(i);
                if ph.p_type == libc::PT_LOAD {
                    ranges.push((bias + ph.p_vaddr, bias + ph.p_vaddr + ph.p_memsz));
                }
                if ph.p_type == libc::PT_NOTE {
                    build_id = note_build_id((bias + ph.p_vaddr) as *const u8, ph.p_memsz as usize).unwrap_or(build_id);
                }
            }
            if !ranges.is_empty() && !path.as_os_str().is_empty() {
                out.push(Module { path, bias, ranges, build_id });
            }
        }
        0
    }
    // SAFETY: the callback only reads what it is handed and writes to `out`.
    unsafe { libc::dl_iterate_phdr(Some(each), (&mut out as *mut Vec<Module>).cast()) };
    out
}

/// The GNU build id in a loaded note segment.
///
/// # Safety
/// `at` must be `len` readable bytes.
unsafe fn note_build_id(at: *const u8, len: usize) -> Option<String> {
    // SAFETY: the caller's.
    let b = unsafe { std::slice::from_raw_parts(at, len) };
    let mut i = 0;
    while i + 12 <= b.len() {
        let word = |o: usize| u32::from_ne_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let (namesz, descsz, kind) = (word(i), word(i + 4), word(i + 8));
        let name_at = i + 12;
        let desc_at = name_at + namesz.next_multiple_of(4);
        let end = desc_at + descsz.next_multiple_of(4);
        if end > b.len() {
            return None;
        }
        if kind == 3 && &b[name_at..name_at + namesz] == b"GNU\0" {
            return Some(b[desc_at..desc_at + descsz].iter().map(|x| format!("{x:02x}")).collect());
        }
        i = end;
    }
    None
}

/// Return addresses symbolized against a list of objects.
pub struct Symbolizer {
    modules: Vec<Module>,
    loaders: HashMap<usize, Option<addr2line::Loader>>,
    /// Where an object is read from in place of the path it was loaded from (a binary replaced since).
    substitute: HashMap<PathBuf, PathBuf>,
}

/// One frame of an address: a function and where in the source, innermost inlined call first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub function: String,
    pub location: String,
}

impl Symbolizer {
    pub fn new(modules: Vec<Module>) -> Symbolizer {
        Symbolizer { modules, loaders: HashMap::new(), substitute: HashMap::new() }
    }

    /// The process's own objects.
    pub fn of_process() -> Symbolizer {
        Symbolizer::new(parse_modules(modules_text()))
    }

    /// Reads the executable (the first object) from `binary`.
    pub fn with_binary(mut self, binary: PathBuf) -> Symbolizer {
        if let Some(m) = self.modules.first() {
            self.substitute.insert(m.path.clone(), binary);
        }
        self
    }

    fn module_of(&self, addr: u64) -> Option<usize> {
        self.modules.iter().position(|m| m.ranges.iter().any(|&(a, b)| (a..b).contains(&addr)))
    }

    /// The frames at `addr`, a return address unless `exact` (the interrupted instruction of the innermost frame).
    pub fn frames(&mut self, addr: u64, exact: bool) -> Vec<Frame> {
        let probe = if exact { addr } else { addr.saturating_sub(1) };
        let Some(i) = self.module_of(probe) else {
            return vec![Frame { function: format!("0x{addr:x}"), location: String::new() }];
        };
        let m = &self.modules[i];
        let name = m.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let offset = probe - m.bias;
        let path = self.substitute.get(&m.path).cloned().unwrap_or_else(|| m.path.clone());
        let loader = self.loaders.entry(i).or_insert_with(|| addr2line::Loader::new(&path).ok());
        let mut out = Vec::new();
        if let Some(l) = loader {
            // Without full debug information (line tables only) the outermost frame's name is the symbol's.
            let symbol = l.find_symbol(offset).map(demangle);
            if let Ok(mut it) = l.find_frames(offset) {
                while let Ok(Some(f)) = it.next() {
                    let function = f
                        .function
                        .as_ref()
                        .and_then(|n| n.demangle().ok().map(|s| s.into_owned()))
                        .or_else(|| symbol.clone())
                        .unwrap_or_else(|| "?".to_string());
                    let location = f.location.map_or_else(String::new, |loc| {
                        format!("{}:{}", loc.file.unwrap_or("?"), loc.line.unwrap_or(0))
                    });
                    out.push(Frame { function, location });
                }
            }
            // Line tables alone may name only the functions inlined at the address: the symbol is the one they are in.
            let leaf = |f: &str| {
                let path = f.split('<').next().unwrap_or(f);
                path.split("::").filter(|p| !p.starts_with('{')).last().unwrap_or(path).to_string()
            };
            if let Some(s) = symbol
                && out.last().is_none_or(|f| leaf(&f.function) != leaf(&s))
            {
                out.push(Frame { function: s, location: format!("{name}+0x{offset:x}") });
            }
        }
        if out.is_empty() {
            out.push(Frame { function: format!("{name}+0x{offset:x}"), location: String::new() });
        }
        out
    }

    /// A stack, the innermost frame's address `exact`, as lines `  function (file:line)`.
    pub fn stack_lines(&mut self, addrs: &[u64]) -> Vec<String> {
        let mut out = Vec::new();
        for (i, &a) in addrs.iter().enumerate() {
            for f in self.frames(a, i == 0) {
                if f.location.is_empty() {
                    out.push(format!("  {}", f.function));
                } else {
                    out.push(format!("  {} ({})", f.function, f.location));
                }
            }
        }
        out
    }

    /// The function names of a stack, outermost first, for folded stacks.
    pub fn names_outermost_first(&mut self, addrs: &[u64]) -> Vec<String> {
        let mut names = Vec::new();
        for (i, &a) in addrs.iter().enumerate() {
            for f in self.frames(a, i == 0) {
                names.push(f.function);
            }
        }
        names.reverse();
        names
    }
}

fn demangle(s: &str) -> String {
    addr2line::demangle_auto(std::borrow::Cow::Borrowed(s), None).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[inline(never)]
    fn here() -> u64 {
        here as fn() -> u64 as usize as u64
    }

    #[test]
    fn the_executable_is_listed_first_with_its_build_id_and_reads_back() {
        let m = loaded();
        assert!(!m.is_empty());
        assert_eq!(m[0].path, std::fs::read_link("/proc/self/exe").unwrap());
        let back = parse_modules(modules_text());
        assert_eq!(back, m);
    }

    #[test]
    fn a_function_of_this_binary_is_named_with_its_file() {
        let mut s = Symbolizer::of_process();
        let frames = s.frames(here() + 1, true);
        assert!(frames.iter().any(|f| f.function.contains("here")), "{frames:?}");
        assert!(frames.iter().any(|f| f.location.contains("symbols.rs")), "{frames:?}");
    }
}
