use fuel_asm::RegId;
use fuel_vm::{
    error::SimpleResult,
    prelude::{Interpreter, MemoryRange},
};
use fuels::core::codec::ABIDecoder;

use crate::visitor::{pretty_print::PrettyPrintVisitor, SwayValue};

pub fn println<S, Tx>(vm: &mut Interpreter<S, Tx, super::MyEcal>, rb: RegId) -> SimpleResult<()> {
    let start = std::time::Instant::now();

    let (type_id, addr, size): (u64, u64, u64) = {
        let addr = vm.registers()[rb];
        let r = MemoryRange::new(addr, 3 * 8)?;
        let bytes: [u8; 3 * 8] = vm.memory()[r.usizes()].try_into().unwrap();
        fuels::core::codec::try_from_bytes(&bytes, super::DECODER_CONFIG).unwrap()
    };
    let type_id = type_id as usize;

    let data = {
        let r = MemoryRange::new(addr, size)?;
        let mut bytes = Vec::with_capacity(size as usize);
        bytes.extend_from_slice(&vm.memory()[r.usizes()]);
        bytes
    };

    let param_type = vm.ecal_state_mut().abi.param_type(type_id);
    let token = ABIDecoder::new(super::DECODER_CONFIG)
        .decode(&param_type, data.as_ref())
        .expect(&format!("{param_type:#?}"));

    let mut visitor = PrettyPrintVisitor::new();
    let value = SwayValue::new(&vm.ecal_state().abi, type_id, token);
    let result = value.accept(&mut visitor);

    println!("{result}");

    let duration = start.elapsed();

    println!("ECAL::print execution time: {duration:?}");

    Ok(())
}
