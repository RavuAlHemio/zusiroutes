use std::fs::DirEntry;
use std::io;
use std::path::PathBuf;

pub struct PathWalkStation {
    pub path: PathBuf,
    pub directories: Vec<DirEntry>,
    pub files: Vec<DirEntry>,
}

pub struct PathWalker {
    dir_stack: Vec<PathBuf>,
}
impl PathWalker {
    pub fn new<P: Into<PathBuf>>(base_path: P) -> Self {
        Self {
            dir_stack: vec![base_path.into()],
        }
    }
}
impl Iterator for PathWalker {
    type Item = Result<PathWalkStation, io::Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let path = self.dir_stack.pop()?;
        let reader = match std::fs::read_dir(&path) {
            Ok(r) => r,
            Err(e) => return Some(Err(e)),
        };

        let mut directories = Vec::new();
        let mut files = Vec::new();
        for entry_res in reader {
            let entry = match entry_res {
                Ok(e) => e,
                Err(e) => return Some(Err(e)),
            };
            match entry.file_type() {
                Ok(ft) => {
                    let ft2 = if ft.is_symlink() {
                        match std::fs::metadata(&entry.path()) {
                            Ok(m) => m.file_type(),
                            Err(e) => return Some(Err(e)),
                        }
                    } else {
                        ft
                    };

                    if ft2.is_dir() {
                        self.dir_stack.push(entry.path());
                        directories.push(entry);
                    } else if ft2.is_file() {
                        files.push(entry);
                    }
                },
                Err(e) => return Some(Err(e)),
            }
        }

        Some(Ok(PathWalkStation {
            path,
            directories,
            files,
        }))
    }
}
