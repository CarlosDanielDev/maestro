//! Guard for the completion files `build.rs` writes to `$OUT_DIR/completions`
//! (#1787). Release tarballs and the Homebrew formula ship those files, so
//! they must be byte-identical to `maestro completions <shell>`, which is
//! where hidden subcommands are filtered out.

use std::path::PathBuf;

use clap_complete::Shell;
use maestro_cli::cli::generate_completions;

#[test]
fn shipped_completion_files_match_maestro_completions() {
    let dir = PathBuf::from(env!("OUT_DIR")).join("completions");
    for (shell, file) in [
        (Shell::Bash, "maestro.bash"),
        (Shell::Zsh, "_maestro"),
        (Shell::Fish, "maestro.fish"),
    ] {
        let path = dir.join(file);
        let shipped = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let mut buf = Vec::<u8>::new();
        generate_completions(shell, &mut buf);
        let expected = String::from_utf8(buf).expect("completion output must be valid UTF-8");
        assert!(
            shipped == expected,
            "{} (built by build.rs) differs from `maestro completions {shell:?}`",
            path.display()
        );
    }
}
