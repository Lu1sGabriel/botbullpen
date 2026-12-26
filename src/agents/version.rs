//! Compares the versions that the programs of the agents tell.

/// Whether `version` is surely older than `minimum`. `None` when it is not three numbers, as the version of a
/// test release, and then nobody can tell.
pub(super) fn is_older_than(version: &str, minimum: &str) -> Option<bool> {
    let numbers = version_numbers(version)?;
    Some(Some(numbers) < version_numbers(minimum))
}

fn version_numbers(version: &str) -> Option<[u64; 3]> {
    let numbers: Option<Vec<u64>> = version.split('.').map(|part| part.parse().ok()).collect();
    numbers?.try_into().ok()
}
