fn main() {
    // The pages are embedded at compile time; without this a change to them alone wouldn't rebuild the app.
    println!("cargo:rerun-if-changed=../dist");
    println!("cargo:rerun-if-env-changed=FINDEX_DODO_ENV");
    println!("cargo:rerun-if-env-changed=FINDEX_DODO_BUSINESS_ID");
    println!("cargo:rerun-if-env-changed=FINDEX_DODO_PRODUCT_IDS");
    println!("cargo:rerun-if-env-changed=FINDEX_DODO_DUAL_PRODUCT_ID");
    println!("cargo:rerun-if-env-changed=FINDEX_LICENSE_API_URL");
    println!("cargo:rerun-if-env-changed=FINDEX_PURCHASE_URL");
    tauri_build::build()
}
