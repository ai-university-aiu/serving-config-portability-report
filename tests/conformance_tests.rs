// Bring in the shared helpers - Purpose: One way to run the command
mod common;
// Import the runner - Purpose: Replay each case
use common::run;

// Mark the next function as a test - Purpose: Recorded behaviour must not drift
#[test]
// Define the test - Purpose: Every case gives the recorded code and bytes
fn conformance_cases_replay() {
    // Find the case folders - Purpose: Each holds one run
    let mut cases: Vec<_> = std::fs::read_dir("conformance/cases").unwrap().map(|e| e.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Require a real suite - Purpose: An empty folder must not pass
    assert!(cases.len() >= 10, "only {} cases", cases.len());
    // For each case - Purpose: Replay it
    for case in cases {
        // Read the arguments, one per line - Purpose: Rebuild the command
        let text = std::fs::read_to_string(case.join("arguments.txt")).unwrap();
        // Split into arguments - Purpose: One per line
        let arguments: Vec<&str> = text.lines().collect();
        // Run - Purpose: Capture the result
        let (code, out, _) = run(&arguments);
        // Read the expected code - Purpose: Compare
        let expected: i32 = std::fs::read_to_string(case.join("expected_exit_code.txt")).unwrap().trim().parse().unwrap();
        // Compare the code - Purpose: Same result
        assert_eq!(code, expected, "{case:?}");
        // Compare the output bytes - Purpose: Same text
        assert_eq!(out, std::fs::read_to_string(case.join("expected_output.txt")).unwrap(), "{case:?}");
    // End of the loop - Purpose: All cases replayed
    }
// End of the test - Purpose: Close it
}
