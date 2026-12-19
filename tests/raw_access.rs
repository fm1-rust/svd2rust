//! Compile a standalone PAC without dependencies and run its accessors on RAM.

use std::{env, fs, path::Path, process::Command};
use svd2rust::{generate, Config, Target};

const SVD: &str = r#"
<device schemaVersion="1.3">
  <name>Demo</name><version>1</version><description>Register access test</description>
  <addressUnitBits>8</addressUnitBits><width>32</width><size>32</size>
  <peripherals>
    <peripheral>
      <name>PORT</name><baseAddress>0x1000</baseAddress>
      <registers>
        <register>
          <name>CTRL</name><addressOffset>0</addressOffset><access>read-write</access>
        </register>
        <register>
          <name>RX</name><addressOffset>4</addressOffset><access>read-only</access>
        </register>
        <register>
          <name>TX</name><addressOffset>4</addressOffset><access>write-only</access>
        </register>
        <register derivedFrom="CTRL">
          <dim>2</dim><dimIncrement>8</dimIncrement>
          <name>SLOT[%s]</name><addressOffset>8</addressOffset>
        </register>
        <cluster>
          <dim>2</dim><dimIncrement>12</dimIncrement>
          <name>LANE[%s]</name><addressOffset>20</addressOffset>
          <register><name>FROM_PTR</name><addressOffset>0</addressOffset></register>
          <register><name>COUNT</name><addressOffset>4</addressOffset></register>
        </cluster>
        <register>
          <dim>2</dim><dimIncrement>8</dimIncrement>
          <name>EXTRA%s</name><addressOffset>40</addressOffset>
        </register>
        <cluster>
          <name>FROM_PTR</name><addressOffset>52</addressOffset>
          <register><name>VALUE</name><addressOffset>0</addressOffset></register>
        </cluster>
      </registers>
    </peripheral>
  </peripherals>
</device>
"#;

const TESTS: &str = r#"
#[test]
fn offsets_and_access_modes() {
    assert_eq!(Port::ptr() as usize, 0x1000);
    let mut words = [0_u32; 14];
    let base = words.as_mut_ptr();
    // SAFETY: All registers are aligned 32-bit words in this live, private array.
    let port = unsafe { port::RegisterBlock::from_ptr(base.cast()) };
    assert_eq!(port.ctrl().as_ptr(), base);
    assert_eq!(port.slot(1).as_ptr(), base.wrapping_add(4));
    assert!(port.slot_iter().map(|r| r.as_ptr())
        .eq([base.wrapping_add(2), base.wrapping_add(4)]));
    assert!(port.lane_iter().map(|lane| lane.count().as_ptr())
        .eq([base.wrapping_add(6), base.wrapping_add(9)]));
    assert_eq!(port.extra1().as_ptr(), base.wrapping_add(12));

    // Both the register and cluster would shadow the raw block constructor.
    assert_eq!(port.lane(0).from_ptr_().as_ptr(), base.wrapping_add(5));
    assert_eq!(port.from_ptr_().value().as_ptr(), base.wrapping_add(13));

    // RX and TX are two views of the same word. RAM has no read side effects.
    assert_eq!(port.rx().as_ptr(), base.wrapping_add(1));
    assert_eq!(port.tx().as_ptr(), port.rx().as_ptr());
    // SAFETY: Every bit pattern is valid in the backing u32.
    unsafe { port.tx().write_with_zero(|w| w.bits(42)) };
    assert_eq!(port.rx().read().bits(), 42);
}

#[cfg(reject)]
pub fn read_write_only(port: &Port) {
    let _ = port.tx().read();
}

#[cfg(reject)]
pub fn move_while_borrowed(port: Port) {
    let ctrl = port.ctrl();
    drop(port);
    let _ = ctrl.read();
}
"#;

#[test]
fn reject_raw_atomics() {
    let mut config = Config::default();
    config.target = Target::None;
    config.raw_access = true;
    config.atomics = true;
    assert!(generate(SVD, &config).is_err());
}

#[test]
fn raw_access() {
    let mut config = Config::default();
    config.target = Target::None;
    config.raw_access = true;
    // Keep bracketed arrays indexed and expand EXTRA%s into separate accessors.
    config.keep_list = true;
    let pac = generate(SVD, &config).unwrap();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let source = dir.join(format!("raw_access_{}.rs", std::process::id()));
    let binary = source.with_extension(env::consts::EXE_EXTENSION);
    fs::write(&source, pac.lib_rs + TESTS).unwrap();

    let mut rustc = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    rustc
        .args(["--edition=2021", "--test", "-Dwarnings"])
        .arg(&source);
    assert!(rustc.arg("-o").arg(&binary).status().unwrap().success());
    assert!(Command::new(&binary).status().unwrap().success());

    let invalid = rustc.args(["--cfg", "reject"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&invalid.stderr);
    assert!(!invalid.status.success());
    assert!(stderr.contains("error[E0599]"), "{stderr}");
    assert!(stderr.contains("error[E0505]"), "{stderr}");
    fs::remove_file(binary).unwrap();
    fs::remove_file(source).unwrap();
}
