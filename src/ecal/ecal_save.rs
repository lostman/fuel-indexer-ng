use fuel_asm::RegId;
use fuel_vm::{
    error::{PanicOrBug, SimpleResult},
    prelude::{Interpreter, MemoryRange, PanicReason},
};
use fuels::core::codec::ABIDecoder;

use crate::visitor::{
    db_save::{self, Value},
    SwayValue,
};

pub fn save<S, Tx>(vm: &mut Interpreter<S, Tx, super::IndexerEcal>, rb: RegId) -> SimpleResult<()> {
    let start = std::time::Instant::now();

    #[cfg(debug_assertions)]
    println!(">> ECAL::save()");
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
    let tokens = ABIDecoder::new(super::DECODER_CONFIG)
        .decode(&param_type, data.as_ref())
        .unwrap();

    let value = SwayValue::new(&vm.ecal_state().abi, type_id as usize, tokens).with_metadata(None);

    let generate_start = std::time::Instant::now();
    let mut visitor = db_save::SaveStmtBuilder::new();
    match value.accept(&mut visitor) {
        Value::Id(_) => (),
        _ => return Err(PanicOrBug::Panic(PanicReason::EcalError)),
    };
    let new_stmt = visitor.build_stmt();
    #[cfg(debug_assertions)]
    println!(">> NEW SAVE STMT: {new_stmt}");
    std::fs::write("insert_stmt.sql", &new_stmt).unwrap();
    let generate_duration: std::time::Duration = generate_start.elapsed();

    let exec_start = std::time::Instant::now();
    let rows_affected =
        futures::executor::block_on(sqlx::query(&new_stmt).execute(&vm.ecal_state().db_pool))
            .unwrap()
            .rows_affected();

    let exec_duration = exec_start.elapsed();
    let duration = start.elapsed();

    println!("ECAL::save: {duration:?}, stmt gen: {generate_duration:?}, stmt exec: {exec_duration:?}, rows affected {rows_affected}");

    Ok(())
}
