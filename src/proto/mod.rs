tonic::include_proto!("chain_processor");

pub const FILE_DESCRIPTOR_SET: &[u8] =
    tonic::include_file_descriptor_set!("chain_processor_descriptor");

pub mod chain_processor_impl;
