use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

#[used]
#[unsafe(link_section = "count")]
static mut RUN_COUNT: u32 = 0;

fn read_u16_as_usize(bytes: &[u8], offset: usize) -> Result<usize, Box<dyn Error>> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or("offset overflow")?
            .try_into()?,
    ) as usize)
}

fn read_u32_as_usize(bytes: &[u8], offset: usize) -> Result<usize, Box<dyn Error>> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or("offset overflow")?
            .try_into()?,
    ) as usize)
}

fn read_u64_as_usize(bytes: &[u8], offset: usize) -> Result<usize, Box<dyn Error>> {
    Ok(u64::from_le_bytes(
        bytes
            .get(offset..offset + 8)
            .ok_or("offset overflow")?
            .try_into()?,
    ) as usize)
}

fn read_c_string(bytes: &[u8], offset: usize) -> Result<&str, Box<dyn Error>> {
    let start = bytes.get(offset..).ok_or("offset overflow")?;
    let end = start
        .iter()
        .position(|&byte| byte == 0)
        .ok_or("string does not terminate")?;
    Ok(std::str::from_utf8(&start[..end])?)
}

fn get_elf64_section<'a>(
    bytes: &'a mut [u8],
    section_name: &'a str,
) -> Result<&'a mut [u8], Box<dyn Error>> {
    // magic word
    if bytes.get(0..4).ok_or("offset overflow")? != b"\x7fELF" {
        return Err("not and elf".into());
    }

    // Check 64 bit
    match *bytes.get(4).ok_or("offset overflow")? {
        1 => return Err("32 bit not supported".into()),
        2 => {}
        _ => return Err("wrong".into()),
    };

    match *bytes.get(5).ok_or("offset overflow")? {
        1 => true,
        2 => return Err("big endian not supported".into()),
        _ => return Err("wrong".into()),
    };

    // ELF64 header fields
    let section_header_offset = read_u64_as_usize(bytes, 0x28)?;
    let section_header_size = read_u16_as_usize(bytes, 0x3a)?;
    let section_header_count = read_u16_as_usize(bytes, 0x3c)?;
    let section_name_table_index = read_u16_as_usize(bytes, 0x3e)?;

    let name_table_header_offset =
        section_header_offset + section_name_table_index * section_header_size;

    let name_table_offset = read_u64_as_usize(bytes, name_table_header_offset + 0x18)?;
    let name_table_size = read_u64_as_usize(bytes, name_table_header_offset + 0x20)?;
    let name_table = bytes
        .get(name_table_offset..name_table_offset + name_table_size)
        .ok_or("offset overflow")?;

    for index in 0..section_header_count {
        let header_offset = section_header_offset + index * section_header_size;

        let name_offset = read_u32_as_usize(bytes, header_offset)?;

        let found_section_name = read_c_string(name_table, name_offset)?;

        if found_section_name == section_name {
            let section_offset = read_u64_as_usize(bytes, header_offset + 0x18)?;
            let section_size = read_u64_as_usize(bytes, header_offset + 0x20)?;

            return Ok(bytes
                .get_mut(section_offset..section_offset + section_size)
                .ok_or("offset overflow")?);
        }
    }

    Err(format!("did not find section {section_name}").into())
}

fn modify_binary(exe: &PathBuf, tmp: &PathBuf, run_count: u32) -> Result<(), Box<dyn Error>> {
    let mut program_bytes = fs::read(&exe)?;

    let target_section = get_elf64_section(&mut program_bytes, "count")?;

    let new_data = &(run_count + 1).to_ne_bytes();
    target_section.copy_from_slice(new_data);

    fs::write(&tmp, program_bytes)?;

    let permissions = fs::metadata(&exe)?.permissions();
    fs::set_permissions(&tmp, permissions)?;

    // renamest the executable, doesnt affect the currently running process
    fs::rename(&tmp, exe)?;

    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let run_count = unsafe { std::ptr::read_volatile(&raw const RUN_COUNT) };

    println!("Run count: {run_count}");

    let exe = env::current_exe()?;
    let tmp = exe.with_extension("tmp");

    if let Err(e) = modify_binary(&exe, &tmp, run_count) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }

    Ok(())
}
