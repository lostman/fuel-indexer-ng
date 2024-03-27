use fuel_asm::RegId;
use fuel_vm::{
    error::SimpleResult,
    prelude::{Interpreter, MemoryRange},
};
use fuels::core::codec::ABIDecoder;

use crate::visitor::{pretty_print::PrettyPrintVisitor, SwayValue};

// This code defines a function that can print any Sway value to STDOUT.
//
// The function takes two arguments:
//     vm: A mutable reference to an Interpreter instance.
//     rb: A RegId representing a register containing the address of the data to print.
// And performs the following steps:
// 1) Read data from memory:
//      It retrieves the address from the register rb.
//      It reads three 64-bit values from memory starting at the retrieved address. These values represent the type ID, address, and size of the data to print.
//      It reads the actual data based on the retrieved address and size.
// 2) Decode data:
//      It uses the type ID to obtain the corresponding parameter type from the ABI.
//      It decodes the data using the ABI decoder and the retrieved parameter type.
// 3) Pretty print:
//      It converts the value to a String and prints it.
pub fn println<S, Tx>(
    vm: &mut Interpreter<S, Tx, super::IndexerEcal>,
    rb: RegId,
) -> SimpleResult<()> {
    let start = std::time::Instant::now();

    // Read type ID, address, and size from memory
    let (type_id, addr, size): (u64, u64, u64) = {
        let addr = vm.registers()[rb];
        let r = MemoryRange::new(addr, 3 * 8)?;
        let bytes: [u8; 3 * 8] = vm.memory()[r.usizes()].try_into().unwrap();
        fuels::core::codec::try_from_bytes(&bytes, super::DECODER_CONFIG).unwrap()
    };

    // Read data from memory based on address and size
    let data = {
        let r = MemoryRange::new(addr, size)?;
        let mut bytes = Vec::with_capacity(size as usize);
        bytes.extend_from_slice(&vm.memory()[r.usizes()]);
        bytes
    };

    // Decode data using ABI decoder
    let param_type = vm.ecal_state_mut().abi.param_type(type_id as usize);
    let token = ABIDecoder::new(super::DECODER_CONFIG)
        .decode(&param_type, data.as_ref())
        .expect(&format!("{param_type:#?}"));

    // Pretty-print and output the decoded data
    let mut visitor = PrettyPrintVisitor::new();
    let value = SwayValue::new(&vm.ecal_state().abi, type_id as usize, token.clone());
    let result = value.accept(&mut visitor);
    println!("{result}");

    let duration = start.elapsed();
    println!("ECAL::print execution time: {duration:?}");

    // Pretty-print and output the decoded data
    let mut visitor = PrettyPrintVisitor::new();
    let mut value = SwayValue::new(&vm.ecal_state().abi, type_id as usize, token);
    value.flatten_option();
    let result = value.accept(&mut visitor);
    println!("{result}");

    Ok(())
}
