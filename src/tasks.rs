//! A local, single-writer notebook. The pet profile is locked for this process.
//! Persist first, then publish a change to the editor so failures are recoverable.
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub done: bool,
    pub text: String,
}
#[derive(Clone, Default)]
pub struct List {
    pub items: Vec<Task>,
    pub removed: Option<(usize, Task)>,
}
pub enum Change {
    Put(Option<usize>, String),
    Check(usize),
    Remove(usize),
    Undo,
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "无效的待办事项")
}
fn title(s: &str) -> io::Result<String> {
    let text = s.trim().replace(['\n', '\r'], " ");
    if text.is_empty() || text.contains('\0') || text.chars().count() > 300 {
        return Err(invalid());
    }
    Ok(text)
}
impl List {
    pub fn load(path: &std::path::Path) -> io::Result<Self> {
        let data = match fs::read_to_string(path) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut out = Self::default();
        for line in data.lines() {
            let (state, text) = line.split_once('\t').ok_or_else(invalid)?;
            if !matches!(state, "0" | "1") {
                return Err(invalid());
            }
            out.items.push(Task {
                done: state == "1",
                text: title(text)?,
            });
        }
        Ok(out)
    }
    pub fn apply(&mut self, change: Change, path: &std::path::Path) -> io::Result<()> {
        let mut next = self.clone();
        match change {
            Change::Put(Some(i), s) => next.items.get_mut(i).ok_or_else(invalid)?.text = title(&s)?,
            Change::Put(None, s) => {
                next.items.insert(
                    0,
                    Task {
                        done: false,
                        text: title(&s)?,
                    },
                );
                if let Some((i, _)) = &mut next.removed {
                    *i += 1;
                }
            }
            Change::Check(i) => {
                let task = next.items.get_mut(i).ok_or_else(invalid)?;
                task.done = !task.done;
            }
            Change::Remove(i) if i < next.items.len() => {
                next.removed = Some((i, next.items.remove(i)))
            }
            Change::Undo => {
                let (i, task) = next.removed.take().ok_or_else(invalid)?;
                next.items.insert(i.min(next.items.len()), task);
            }
            _ => return Err(invalid()),
        }
        let tmp: PathBuf = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options.open(&tmp)?;
        let write = (|| {
            for task in &next.items {
                writeln!(file, "{}\t{}", task.done as u8, task.text)?;
            }
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)
        })();
        if let Err(e) = write {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        *self = next;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_chinese_undo_and_restart() {
        let dir = std::env::temp_dir().join(format!("nuomi-tasks-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("todo.txt");
        let mut list = List::default();
        let mut apply = |c| list.apply(c, &path).unwrap();
        apply(Change::Put(None, "给猫添水".into()));
        apply(Change::Check(0));
        apply(Change::Put(Some(0), "  添水 & 换粮 🐾 <3  ".into()));
        apply(Change::Remove(0));
        apply(Change::Put(None, "  清理\n猫砂盆".into()));
        apply(Change::Undo);
        let saved = List::load(&path).unwrap();
        assert_eq!(saved.items, list.items);
        assert_eq!(saved.items[0].text, "清理 猫砂盆");
        assert!(saved.items[1].done);
        assert_eq!(saved.items[1].text, "添水 & 换粮 🐾 <3");
        for c in [
            Change::Put(None, "   ".into()),
            Change::Check(3),
            Change::Put(Some(0), "a".repeat(301)),
        ] {
            assert!(list.apply(c, &path).is_err());
        }
        assert!(list.apply(Change::Remove(1), &dir).is_err());
        assert_eq!(saved.items, list.items);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
