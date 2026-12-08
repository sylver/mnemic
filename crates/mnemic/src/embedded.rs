include!(concat!(env!("OUT_DIR"), "/embedded_types.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_packages_are_sorted_and_match_the_layout() {
        let names: Vec<&str> = PACKAGES.iter().map(|package| package.name).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted, "build.rs must sort packages by name");
        assert!(names.contains(&"shadow"), "shadow is an official package");
        for package in PACKAGES {
            let paths: Vec<&str> = package.files.iter().map(|file| file.path).collect();
            let mut sorted_paths = paths.clone();
            sorted_paths.sort();
            assert_eq!(paths, sorted_paths, "{} files are not sorted", package.name);
            let entries: Vec<mnemic_core::PackageEntry<'_>> = package
                .files
                .iter()
                .map(|file| mnemic_core::PackageEntry {
                    path: file.path,
                    body: mnemic_core::PackageBody::File(file.bytes),
                })
                .collect();
            if let Err(err) = mnemic_core::read_package(&entries) {
                panic!("{err}");
            }
        }
    }

    #[test]
    fn a_broken_package_names_the_file() {
        let bytes = b"name";
        let entries = [
            mnemic_core::PackageEntry {
                path: "shadow.toml",
                body: mnemic_core::PackageBody::File(bytes),
            },
            mnemic_core::PackageEntry {
                path: "skill/SKILL.md",
                body: mnemic_core::PackageBody::NotAFile,
            },
        ];
        let err = mnemic_core::read_package(&entries).expect_err("symlink");
        let text = err.to_string();
        assert!(text.contains("skill/SKILL.md"), "{text}");
    }
}
