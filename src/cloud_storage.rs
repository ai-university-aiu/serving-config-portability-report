// Import the error type - Purpose: Failures carry exit codes
use crate::error_model::ToolError;
// Import the storage items - Purpose: This adapter provides them and reuses the local one
use crate::storage_adapter::{storage_adapter_is_cloud_address, storage_adapter_too_large, LocalStorage, StorageAdapter};
// Import the store traits - Purpose: Read, size, and write objects
use object_store::{path::Path, ObjectStore, ObjectStoreExt};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define a parsed cloud address - Purpose: Scheme, container, and key
pub struct CloudLocation {
    // The address scheme - Purpose: Chooses the platform
    pub scheme: String,
    // The bucket or container - Purpose: Where the object lives
    pub container: String,
    // The object key - Purpose: Which object
    pub key: String,
// End of the address - Purpose: Close it
}

// Define the store factory type - Purpose: Tests supply an in memory store
pub type StoreFactory = Box<dyn Fn(&CloudLocation) -> Result<Arc<dyn ObjectStore>, ToolError>>;

// Define the adapter - Purpose: Holds the factory
pub struct CloudStorage {
    // How to open a store - Purpose: Real or simulated
    factory: StoreFactory,
// End of the adapter - Purpose: Close it
}

// Define a function called cloud_storage_parse with parameter location - Purpose: Split a cloud address
pub fn cloud_storage_parse(location: &str) -> Result<CloudLocation, ToolError> {
    // Define the refusal - Purpose: One message
    let bad = || ToolError::error_model_unreadable(format!("{location} is not a gs://, s3://, or abfss:// object address"));
    // Split the scheme - Purpose: Before the separator
    let (scheme, rest) = location.split_once("://").ok_or_else(bad)?;
    // Split the container from the key - Purpose: At the first slash
    let (mut container, key) = rest.split_once('/').ok_or_else(bad)?;
    // Conditional block: drop the account host of a long Azure address - Purpose: The account comes from the environment
    if scheme == "abfss" {
        // Conditional block: keep only the container before the at sign - Purpose: container at account form
        if let Some((name, _)) = container.split_once('@') { container = name; }
    // End of the check - Purpose: Azure handled
    }
    // Conditional block: refuse unknown schemes and empty or dotted parts - Purpose: No surprising paths
    if !["gs", "s3", "abfss"].contains(&scheme) || container.is_empty() || key.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        // Return the refusal - Purpose: Unreadable location
        return Err(bad());
    // End of the check - Purpose: Sound
    }
    // Return the parts - Purpose: Success
    Ok(CloudLocation { scheme: scheme.into(), container: container.into(), key: key.into() })
// End of the function - Purpose: Close the parser
}

// Define a function called cloud_storage_open_platform with a location - Purpose: Build a real store from the environment
fn cloud_storage_open_platform(location: &CloudLocation) -> Result<Arc<dyn ObjectStore>, ToolError> {
    // Conditional block: choose the platform by scheme - Purpose: Only built features are reachable
    match location.scheme.as_str() {
        // Compile this arm only with the Google feature - Purpose: Optional platform
        #[cfg(feature = "google_cloud")]
        // Google Cloud Storage - Purpose: gs addresses
        "gs" => {
            // Start from the environment - Purpose: Standard credential search
            let mut builder = object_store::gcp::GoogleCloudStorageBuilder::from_env().with_bucket_name(&location.container);
            // Conditional block: a local test emulator when named - Purpose: Test without a cloud account
            if let Some(host) = std::env::var("STORAGE_EMULATOR_HOST").ok().filter(|h| !h.trim().is_empty()) {
                // Add the plain http scheme when absent - Purpose: Emulators are local
                let base = if host.contains("://") { host } else { format!("http://{host}") };
                // Build the credential that turns signing off - Purpose: No secret is sent
                let key = serde_json::json!({"private_key": "none", "private_key_id": "none", "client_email": "none", "disable_oauth": true, "gcs_base_url": base});
                // Start afresh with it - Purpose: Skip the real credential search and allow http
                builder = object_store::gcp::GoogleCloudStorageBuilder::new().with_bucket_name(&location.container).with_service_account_key(key.to_string()).with_client_options(object_store::ClientOptions::new().with_allow_http(true));
            // End of the check - Purpose: Builder chosen
            }
            // Build the store - Purpose: Report failures
            builder.build().map(|s| Arc::new(s) as Arc<dyn ObjectStore>).map_err(cloud_storage_failure)
        }
        // Compile this arm only with the Amazon feature - Purpose: Optional platform
        #[cfg(feature = "amazon_web_services")]
        // Amazon Simple Storage Service - Purpose: s3 addresses
        "s3" => object_store::aws::AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map(|s| Arc::new(s) as Arc<dyn ObjectStore>).map_err(cloud_storage_failure),
        // Compile this arm only with the Microsoft feature - Purpose: Optional platform
        #[cfg(feature = "microsoft_azure")]
        // Azure storage - Purpose: abfss addresses
        "abfss" => object_store::azure::MicrosoftAzureBuilder::from_env().with_container_name(&location.container).build().map(|s| Arc::new(s) as Arc<dyn ObjectStore>).map_err(cloud_storage_failure),
        // A platform not built in - Purpose: Name the features
        _ => Err(ToolError::error_model_unreadable(format!("{} addresses need a build with the matching feature: google_cloud, amazon_web_services, or microsoft_azure", location.scheme))),
    // End of the choice - Purpose: Close it
    }
// End of the function - Purpose: Close the builder
}

// Define a function called cloud_storage_failure with parameter error - Purpose: Turn a store failure into ours
fn cloud_storage_failure(error: object_store::Error) -> ToolError {
    // Keep the first line only - Purpose: Service answers can be long
    ToolError::error_model_unreadable(format!("cloud storage: {}", error.to_string().lines().next().unwrap_or("failed")))
// End of the function - Purpose: Close it
}

// Define a function called cloud_storage_wait with a future - Purpose: Run one network operation to the end
fn cloud_storage_wait<T>(work: impl std::future::Future<Output = Result<T, ToolError>>) -> Result<T, ToolError> {
    // Build a small runtime - Purpose: One operation at a time is enough
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| ToolError::error_model_unreadable(format!("cloud storage: {e}")))?;
    // Wait for the result - Purpose: The program is otherwise synchronous
    runtime.block_on(work)
// End of the function - Purpose: Close it
}

// Group the constructors - Purpose: Two ways to build
impl CloudStorage {
    // Define a function called cloud_storage_new with parameter factory - Purpose: Use a given factory
    pub fn cloud_storage_new(factory: StoreFactory) -> CloudStorage {
        // Return the adapter - Purpose: Keep the factory
        CloudStorage { factory }
    // End of the function - Purpose: Close it
    }
    // Define a function called cloud_storage_from_environment - Purpose: Use real platform credentials
    pub fn cloud_storage_from_environment() -> CloudStorage {
        // Use the platform builder - Purpose: The default
        CloudStorage::cloud_storage_new(Box::new(cloud_storage_open_platform))
    // End of the function - Purpose: Close it
    }
    // Define a function called cloud_storage_open with parameter location - Purpose: Get the store and object path
    fn cloud_storage_open(&self, location: &str) -> Result<(Arc<dyn ObjectStore>, Path), ToolError> {
        // Split the address - Purpose: Refuse bad forms
        let parts = cloud_storage_parse(location)?;
        // Parse the key - Purpose: The store's path form
        let path = Path::parse(&parts.key).map_err(|e| ToolError::error_model_unreadable(format!("{location}: {e}")))?;
        // Open the store - Purpose: By factory
        Ok(((self.factory)(&parts)?, path))
    // End of the function - Purpose: Close it
    }
// End of the constructors - Purpose: Close it
}

// Implement the storage operations - Purpose: Cloud addresses go to stores, the rest to local files
impl StorageAdapter for CloudStorage {
    // Define the read - Purpose: Check the size before loading
    fn storage_adapter_read(&self, location: &str, maximum_bytes: u64) -> Result<Vec<u8>, ToolError> {
        // Conditional block: local paths - Purpose: Same behaviour as the default build
        if !storage_adapter_is_cloud_address(location) { return LocalStorage.storage_adapter_read(location, maximum_bytes); }
        // Open the store - Purpose: Find the object
        let (store, path) = self.cloud_storage_open(location)?;
        // Run the request - Purpose: One download
        cloud_storage_wait(async {
            // Ask for the object - Purpose: The answer states its size first
            let result = store.get(&path).await.map_err(cloud_storage_failure)?;
            // Conditional block: refuse oversize before downloading - Purpose: Bounded memory
            if result.meta.size > maximum_bytes { return Err(storage_adapter_too_large(location, maximum_bytes)); }
            // Download the body - Purpose: Within the limit
            Ok(result.bytes().await.map_err(cloud_storage_failure)?.to_vec())
        // End of the request - Purpose: Close it
        })
    // End of the function - Purpose: Close the read
    }
    // Define the write - Purpose: Save the report
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Result<(), ToolError> {
        // Conditional block: local paths - Purpose: Same behaviour as the default build
        if !storage_adapter_is_cloud_address(location) { return LocalStorage.storage_adapter_write(location, bytes); }
        // Open the store - Purpose: Find the place
        let (store, path) = self.cloud_storage_open(location)?;
        // Run the request - Purpose: One upload
        cloud_storage_wait(async { store.put(&path, bytes.to_vec().into()).await.map(|_| ()).map_err(cloud_storage_failure) })
    // End of the function - Purpose: Close the write
    }
// End of the implementation - Purpose: Close it
}
