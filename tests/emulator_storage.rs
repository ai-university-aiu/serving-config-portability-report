// Compile this file only with all three platforms - Purpose: Each test needs its adapter
#![cfg(all(feature = "google_cloud", feature = "amazon_web_services", feature = "microsoft_azure"))]
// Import the JSON value type - Purpose: Read reports
use serde_json::Value;
// Import the process runner - Purpose: Run the real program
use std::process::Command;

// Define a function called enabled - Purpose: Never touch the network unless asked
fn enabled() -> bool {
    // Read the switch - Purpose: Off by default
    let on = std::env::var("EMULATOR_TESTS").as_deref() == Ok("1");
    // Conditional block: explain a skip - Purpose: Never look like a silent pass
    if !on { println!("SKIPPED: set EMULATOR_TESTS=1 with the emulators running"); }
    // Return the switch - Purpose: Caller decides
    on
// End of the function - Purpose: Close it
}

// Define a function called curl with arguments - Purpose: Prepare buckets and objects outside the adapter
fn curl(arguments: &[&str]) -> String {
    // Run curl - Purpose: A tool independent of the code under test
    let output = Command::new("curl").args(["-s", "--max-time", "30"]).args(arguments).output().unwrap();
    // Return what it printed - Purpose: For checks
    String::from_utf8_lossy(&output.stdout).into_owned()
// End of the function - Purpose: Close it
}

// Define a function called program with environment and arguments - Purpose: Run the built program with only the given variables
fn program(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String, String) {
    // Run with a cleared environment - Purpose: No real credential can leak in
    let output = Command::new(env!("CARGO_BIN_EXE_serving_config_portability_report")).env_clear().envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and text - Purpose: For checks
    (output.status.code().unwrap(), String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned())
// End of the function - Purpose: Close it
}

// Define the example input - Purpose: One exact field
const INPUT: &str = "{\"instance_count\":2}";

// Define a function called report with environment, input, and output - Purpose: The command used by every test
fn report(environment: &[(&str, &str)], input: &str, output: &str) -> (i32, String, String) {
    // Run report - Purpose: Read and write through the adapter
    program(environment, &["report", "--input", input, "--source_platform", "azure", "--target_platform", "vertex", "--report_file", output])
// End of the function - Purpose: Close it
}

// Define the Amazon variables - Purpose: Dummy values only
const AMAZON: [(&str, &str); 5] = [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "test"), ("AWS_SECRET_ACCESS_KEY", "test")];

// Mark the next function as a test - Purpose: Amazon emulator round trip
#[test]
// Define the test - Purpose: Read an input and write a report through moto
fn test_amazon_moto() {
    // Conditional block: skip unless enabled - Purpose: Default runs stay offline
    if !enabled() { return; }
    // Create the bucket - Purpose: A name unique to this tool
    curl(&["--aws-sigv4", "aws:amz:us-east-1:s3", "--user", "test:test", "-X", "PUT", "http://127.0.0.1:5001/serving-config-portability-report-test"]);
    // Store the input outside the adapter - Purpose: Independent setup
    curl(&["--aws-sigv4", "aws:amz:us-east-1:s3", "--user", "test:test", "-X", "PUT", "-H", "Content-Type: application/json", "--data-binary", INPUT, "http://127.0.0.1:5001/serving-config-portability-report-test/in.json"]);
    // Run the report - Purpose: Both directions through the adapter
    let (code, out, err) = report(&AMAZON, "s3://serving-config-portability-report-test/in.json", "s3://serving-config-portability-report-test/out.json");
    // Check the code - Purpose: Exact field
    assert_eq!(code, 0, "{err}");
    // Read the written object back - Purpose: Prove the bytes
    let (again, text, problem) = program(&AMAZON, &["report", "--input", "s3://serving-config-portability-report-test/in.json", "--source_platform", "azure", "--target_platform", "vertex", "--mapping", "s3://serving-config-portability-report-test/out.json"]);
    // The written report is not a mapping table, which proves it was read - Purpose: Schema error naming the report keys
    assert!(again == 2 && problem.contains("report_format_version"), "{again} {text} {problem}");
    // Check the printed report - Purpose: Sound JSON
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["summary"]["exact"], 1);
    // Check a missing object - Purpose: Exit code three
    assert_eq!(report(&AMAZON, "s3://serving-config-portability-report-test/absent.json", "s3://serving-config-portability-report-test/o.json").0, 3);
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Azure emulator round trip
#[test]
// Define the test - Purpose: Write and read through Azurite
fn test_microsoft_azurite() {
    // Conditional block: skip unless enabled - Purpose: Default runs stay offline
    if !enabled() { return; }
    // Name the variables - Purpose: The public development account
    let environment = [("AZURE_STORAGE_USE_EMULATOR", "true")];
    // Make a local input - Purpose: Upload it through the adapter as a report first
    let local = std::env::temp_dir().join(format!("serving_config_azurite_{}.json", std::process::id()));
    // Write it - Purpose: Input file
    std::fs::write(&local, INPUT).unwrap();
    // Create the container with the storage tool of the adapter's own emulator - Purpose: Needs a signed request
    azure_container("serving-config-portability-report-test");
    // Write a report to the container - Purpose: Upload through the adapter
    let (code, _, err) = report(&environment, local.to_str().unwrap(), "abfss://serving-config-portability-report-test/out.json");
    // Check the code - Purpose: Success
    assert_eq!(code, 0, "{err}");
    // Read it back as a mapping table - Purpose: Its keys appear in the refusal, proving the download
    let (again, _, problem) = program(&environment, &["validate", "--mapping", "abfss://serving-config-portability-report-test/out.json"]);
    // Check - Purpose: The stored report was read
    assert!(again == 2 && problem.contains("report_format_version"), "{again} {problem}");
    // Check a missing object - Purpose: Exit code three
    assert_eq!(program(&environment, &["validate", "--mapping", "abfss://serving-config-portability-report-test/absent.json"]).0, 3);
// End of the test - Purpose: Close it
}

// Define a function called azure_container with a name - Purpose: Create a container with a signed request
fn azure_container(name: &str) {
    // Define the signing script - Purpose: The public development key of Azurite, with the Python standard library
    let script = "import base64,hashlib,hmac,sys,urllib.request,email.utils\nn=sys.argv[1];a='devstoreaccount1'\nk=base64.b64decode('Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==')\nd=email.utils.formatdate(usegmt=True)\ns='PUT\\n\\n\\n\\n\\ntext/plain\\n\\n\\n\\n\\n\\n\\nx-ms-date:'+d+'\\nx-ms-version:2021-08-06\\n/'+a+'/'+a+'/'+n+'\\nrestype:container'\ng=base64.b64encode(hmac.new(k,s.encode(),hashlib.sha256).digest()).decode()\nr=urllib.request.Request('http://127.0.0.1:10000/'+a+'/'+n+'?restype=container',method='PUT',data=b'',headers={'x-ms-date':d,'x-ms-version':'2021-08-06','Authorization':'SharedKey '+a+':'+g,'Content-Length':'0','Content-Type':'text/plain'})\ntry: urllib.request.urlopen(r)\nexcept urllib.error.HTTPError as e:\n if e.code!=409: print(e.read());sys.exit(1)\n";
    // Run it isolated - Purpose: No local module can interfere
    let output = Command::new("python3").args(["-I", "-c", script, name]).output().unwrap();
    // Require success - Purpose: Otherwise the test cannot run
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
// End of the function - Purpose: Close it
}

// Mark the next function as a test - Purpose: Google emulator read
#[test]
// Define the test - Purpose: Read through fake-gcs-server, writing is an emulator limit
fn test_google_fake_server() {
    // Conditional block: skip unless enabled - Purpose: Default runs stay offline
    if !enabled() { return; }
    // Name the variables - Purpose: Point at the emulator
    let environment = [("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")];
    // Create the bucket - Purpose: A name unique to this tool
    curl(&["-X", "POST", "-H", "Content-Type: application/json", "-d", "{\"name\":\"serving-config-portability-report-test\"}", "http://127.0.0.1:4443/storage/v1/b?project=test"]);
    // Store the input through the emulator's own interface - Purpose: Independent setup
    curl(&["-X", "POST", "-H", "Content-Type: application/json", "--data-binary", INPUT, "http://127.0.0.1:4443/upload/storage/v1/b/serving-config-portability-report-test/o?uploadType=media&name=in.json"]);
    // Read through the adapter - Purpose: Print the report
    let (code, out, err) = program(&environment, &["report", "--input", "gs://serving-config-portability-report-test/in.json", "--source_platform", "azure", "--target_platform", "vertex"]);
    // Check - Purpose: Success
    assert!(code == 0 && serde_json::from_str::<Value>(&out).unwrap()["summary"]["exact"] == 1, "{code} {err}");
    // Attempt a write - Purpose: Record what the emulator does with it
    let (written, _, problem) = report(&environment, "gs://serving-config-portability-report-test/in.json", "gs://serving-config-portability-report-test/out.json");
    // Print the result - Purpose: Success or the known limit
    println!("write to fake-gcs-server: exit {written} {problem}");
// End of the test - Purpose: Close it
}
