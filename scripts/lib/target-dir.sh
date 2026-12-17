# shellcheck shell=bash
#
# target-dir.sh - warn when CARGO_TARGET_DIR points into another worktree.
#
#   source "$(git rev-parse --show-toplevel)/scripts/lib/target-dir.sh"
#   legaia_check_target_dir [CHECKOUT]   # returns 1 (and warns) when foreign
#
# Cargo keys a workspace member's artefacts by its path relative to the
# workspace root, so a build from one checkout into another worktree's target/
# reuses that tree's compiled crates wherever the fingerprints agree, and a
# binary or test result can come from the other branch's source. The check
# names the other worktree. `scripts/ci/lane_guards.py` (`foreign_target_dir`)
# applies the same rule in the Python drivers.

legaia_check_target_dir() {
    local target="${CARGO_TARGET_DIR:-}"
    [[ -n "$target" ]] || return 0
    local here="${1:-}"
    if [[ -z "$here" ]]; then
        here="$(git rev-parse --show-toplevel 2>/dev/null)" || return 0
    fi
    here="$(realpath -m "$here")"
    target="$(realpath -m "$target")"
    case "$target/" in
        "$here"/*) return 0 ;;
    esac
    local key tree
    while read -r key tree; do
        [[ "$key" == worktree ]] || continue
        tree="$(realpath -m "$tree")"
        [[ "$tree" == "$here" ]] && continue
        case "$target/" in
            "$tree"/*)
                printf 'warning: CARGO_TARGET_DIR=%s is inside another worktree (%s); a build from %s reuses that tree'"'"'s artefacts (members are keyed by relative path). Unset it or use %s/target.\n' \
                    "$CARGO_TARGET_DIR" "$tree" "$here" "$here" >&2
                return 1
                ;;
        esac
    done < <(git -C "$here" worktree list --porcelain 2>/dev/null)
    return 0
}
