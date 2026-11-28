//! Flattened device tree: a builder, the tree for this machine, and a small
//! parser used by tests and the `dtb` dump.

use std::collections::HashMap;

const MAGIC: u32 = 0xd00d_feed;
const BEGIN_NODE: u32 = 1;
const END_NODE: u32 = 2;
const PROP: u32 = 3;
const NOP: u32 = 4;
const END: u32 = 9;

/// Builds a DTB in the standard binary format (version 17).
#[derive(Default)]
pub struct Builder {
    structure: Vec<u8>,
    strings: Vec<u8>,
    offsets: HashMap<String, u32>,
    depth: usize,
}

fn pad4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

impl Builder {
    pub fn new() -> Builder {
        Builder::default()
    }

    fn token(&mut self, t: u32) {
        self.structure.extend_from_slice(&t.to_be_bytes());
    }

    pub fn begin(&mut self, name: &str) -> &mut Self {
        self.token(BEGIN_NODE);
        self.structure.extend_from_slice(name.as_bytes());
        self.structure.push(0);
        pad4(&mut self.structure);
        self.depth += 1;
        self
    }

    pub fn end(&mut self) -> &mut Self {
        self.token(END_NODE);
        self.depth -= 1;
        self
    }

    pub fn prop(&mut self, name: &str, value: &[u8]) -> &mut Self {
        let off = match self.offsets.get(name) {
            Some(&o) => o,
            None => {
                let o = self.strings.len() as u32;
                self.strings.extend_from_slice(name.as_bytes());
                self.strings.push(0);
                self.offsets.insert(name.to_string(), o);
                o
            }
        };
        self.token(PROP);
        self.structure.extend_from_slice(&(value.len() as u32).to_be_bytes());
        self.structure.extend_from_slice(&off.to_be_bytes());
        self.structure.extend_from_slice(value);
        pad4(&mut self.structure);
        self
    }

    pub fn empty(&mut self, name: &str) -> &mut Self {
        self.prop(name, &[])
    }

    pub fn u32(&mut self, name: &str, v: u32) -> &mut Self {
        self.prop(name, &v.to_be_bytes())
    }

    pub fn cells(&mut self, name: &str, cells: &[u32]) -> &mut Self {
        let v: Vec<u8> = cells.iter().flat_map(|c| c.to_be_bytes()).collect();
        self.prop(name, &v)
    }

    /// A `reg` style pair of 64-bit address and size (two cells each).
    pub fn reg64(&mut self, name: &str, addr: u64, size: u64) -> &mut Self {
        self.cells(name, &[(addr >> 32) as u32, addr as u32, (size >> 32) as u32, size as u32])
    }

    pub fn str(&mut self, name: &str, s: &str) -> &mut Self {
        let mut v = s.as_bytes().to_vec();
        v.push(0);
        self.prop(name, &v)
    }

    pub fn strs(&mut self, name: &str, list: &[&str]) -> &mut Self {
        let mut v = Vec::new();
        for s in list {
            v.extend_from_slice(s.as_bytes());
            v.push(0);
        }
        self.prop(name, &v)
    }

    /// Produce the blob.
    pub fn finish(mut self) -> Vec<u8> {
        assert_eq!(self.depth, 0, "unbalanced device tree nodes");
        self.token(END);
        let header = 40usize;
        let rsv_off = header;
        let rsv_len = 16; // one terminating entry
        let struct_off = rsv_off + rsv_len;
        let strings_off = struct_off + self.structure.len();
        let total = (strings_off + self.strings.len()).div_ceil(8) * 8;
        let mut out = Vec::with_capacity(total);
        for v in [
            MAGIC,
            total as u32,
            struct_off as u32,
            strings_off as u32,
            rsv_off as u32,
            17,
            16,
            0,
            self.strings.len() as u32,
            self.structure.len() as u32,
        ] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(&self.structure);
        out.extend_from_slice(&self.strings);
        out.resize(total, 0);
        out
    }
}

/// Settings that go into the machine's device tree.
#[derive(Clone, Debug)]
pub struct MachineInfo {
    pub ram_base: u64,
    pub ram_size: u64,
    pub timebase: u32,
    pub bootargs: String,
    pub has_disk: bool,
}

/// phandles used in the tree.
const PH_CPU_INTC: u32 = 1;
const PH_PLIC: u32 = 2;
const PH_TEST: u32 = 3;

/// The device tree describing this machine.
pub fn machine_dtb(m: &MachineInfo) -> Vec<u8> {
    use crate::dev::{clint, plic, syscon, uart, virtio};
    let mut b = Builder::new();
    b.begin("");
    b.u32("#address-cells", 2).u32("#size-cells", 2);
    b.str("compatible", "lathe,virt").str("model", "lathe RV64 virtual machine");

    b.begin("chosen");
    b.str("bootargs", &m.bootargs);
    b.str("stdout-path", &format!("/soc/serial@{:x}", uart::BASE));
    b.end();

    b.begin(&format!("memory@{:x}", m.ram_base));
    b.str("device_type", "memory").reg64("reg", m.ram_base, m.ram_size);
    b.end();

    b.begin("cpus");
    b.u32("#address-cells", 1).u32("#size-cells", 0).u32("timebase-frequency", m.timebase);
    b.begin("cpu@0");
    b.str("device_type", "cpu").u32("reg", 0).str("status", "okay").str("compatible", "riscv");
    b.str("riscv,isa", "rv64imac_zicsr_zifencei");
    b.str("riscv,isa-base", "rv64i");
    b.strs("riscv,isa-extensions", &["i", "m", "a", "c", "zicsr", "zifencei"]);
    b.str("mmu-type", "riscv,sv39");
    b.begin("interrupt-controller");
    b.u32("#interrupt-cells", 1).empty("interrupt-controller").str("compatible", "riscv,cpu-intc");
    b.u32("phandle", PH_CPU_INTC);
    b.end();
    b.end();
    b.end();

    b.begin("soc");
    b.u32("#address-cells", 2).u32("#size-cells", 2).str("compatible", "simple-bus").empty("ranges");

    b.begin(&format!("test@{:x}", syscon::BASE));
    b.strs("compatible", &["sifive,test1", "sifive,test0", "syscon"]);
    b.reg64("reg", syscon::BASE, syscon::SIZE).u32("phandle", PH_TEST);
    b.end();

    b.begin("poweroff");
    b.str("compatible", "syscon-poweroff").u32("regmap", PH_TEST).u32("offset", 0).u32("value", 0x5555);
    b.end();

    b.begin("reboot");
    b.str("compatible", "syscon-reboot").u32("regmap", PH_TEST).u32("offset", 0).u32("value", 0x7777);
    b.end();

    b.begin(&format!("clint@{:x}", clint::BASE));
    b.strs("compatible", &["sifive,clint0", "riscv,clint0"]);
    b.reg64("reg", clint::BASE, clint::SIZE);
    b.cells("interrupts-extended", &[PH_CPU_INTC, 3, PH_CPU_INTC, 7]);
    b.end();

    b.begin(&format!("plic@{:x}", plic::BASE));
    b.strs("compatible", &["sifive,plic-1.0.0", "riscv,plic0"]);
    b.reg64("reg", plic::BASE, plic::SIZE);
    b.u32("#address-cells", 0).u32("#interrupt-cells", 1).empty("interrupt-controller");
    b.cells("interrupts-extended", &[PH_CPU_INTC, 11, PH_CPU_INTC, 9]);
    b.u32("riscv,ndev", (plic::NSOURCES - 1) as u32).u32("phandle", PH_PLIC);
    b.end();

    b.begin(&format!("serial@{:x}", uart::BASE));
    b.str("compatible", "ns16550a").reg64("reg", uart::BASE, uart::SIZE);
    b.u32("clock-frequency", 3_686_400).u32("interrupts", uart::IRQ).u32("interrupt-parent", PH_PLIC);
    b.end();

    if m.has_disk {
        b.begin(&format!("virtio_mmio@{:x}", virtio::BASE));
        b.str("compatible", "virtio,mmio").reg64("reg", virtio::BASE, virtio::SIZE);
        b.u32("interrupts", virtio::IRQ).u32("interrupt-parent", PH_PLIC);
        b.end();
    }

    b.end(); // soc
    b.end(); // root
    b.finish()
}

/// A parsed node.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub name: String,
    pub props: Vec<(String, Vec<u8>)>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn prop(&self, name: &str) -> Option<&[u8]> {
        self.props.iter().find(|p| p.0 == name).map(|p| p.1.as_slice())
    }

    pub fn prop_str(&self, name: &str) -> Option<String> {
        let v = self.prop(name)?;
        Some(String::from_utf8_lossy(v.strip_suffix(&[0]).unwrap_or(v)).into_owned())
    }

    pub fn prop_u32(&self, name: &str) -> Option<u32> {
        let v = self.prop(name)?;
        Some(u32::from_be_bytes(v.get(..4)?.try_into().ok()?))
    }

    /// Find a node by path such as `/cpus/cpu@0`.
    pub fn find(&self, path: &str) -> Option<&Node> {
        let mut n = self;
        for part in path.split('/').filter(|p| !p.is_empty()) {
            n = n.children.iter().find(|c| c.name == part || c.name.split('@').next() == Some(part))?;
        }
        Some(n)
    }

    /// Render in a dts-like text form.
    pub fn to_text(&self, depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        let name = if self.name.is_empty() { "/" } else { &self.name };
        out.push_str(&format!("{pad}{name} {{\n"));
        for (k, v) in &self.props {
            out.push_str(&format!("{pad}    {k}"));
            if !v.is_empty() {
                out.push_str(" = ");
                let printable =
                    v.last() == Some(&0) && v[..v.len() - 1].iter().all(|&c| c == 0 || (32..127).contains(&c));
                if printable && v.len() > 1 {
                    let parts: Vec<String> = v[..v.len() - 1]
                        .split(|&c| c == 0)
                        .map(|s| format!("\"{}\"", String::from_utf8_lossy(s)))
                        .collect();
                    out.push_str(&parts.join(", "));
                } else if v.len() % 4 == 0 {
                    let cells: Vec<String> =
                        v.chunks(4).map(|c| format!("{:#x}", u32::from_be_bytes(c.try_into().unwrap()))).collect();
                    out.push_str(&format!("<{}>", cells.join(" ")));
                } else {
                    let bytes: Vec<String> = v.iter().map(|b| format!("{b:02x}")).collect();
                    out.push_str(&format!("[{}]", bytes.join(" ")));
                }
            }
            out.push_str(";\n");
        }
        for c in &self.children {
            c.to_text(depth + 1, out);
        }
        out.push_str(&format!("{pad}}};\n"));
    }
}

fn be32(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4).map(|s| u32::from_be_bytes(s.try_into().unwrap())).ok_or_else(|| "truncated device tree".into())
}

/// Parse a DTB blob into its root node.
pub fn parse(b: &[u8]) -> Result<Node, String> {
    if be32(b, 0)? != MAGIC {
        return Err("bad device tree magic".into());
    }
    let st = be32(b, 8)? as usize;
    let strs = be32(b, 12)? as usize;
    let cstr = |o: usize| -> String {
        let end = b[o..].iter().position(|&c| c == 0).map(|p| o + p).unwrap_or(b.len());
        String::from_utf8_lossy(&b[o..end]).into_owned()
    };
    let mut pos = st;
    let mut stack: Vec<Node> = Vec::new();
    let mut root = None;
    loop {
        let tok = be32(b, pos)?;
        pos += 4;
        match tok {
            BEGIN_NODE => {
                let name = cstr(pos);
                pos += name.len() + 1;
                pos = pos.div_ceil(4) * 4;
                stack.push(Node { name, ..Default::default() });
            }
            END_NODE => {
                let n = stack.pop().ok_or("unbalanced END_NODE")?;
                match stack.last_mut() {
                    Some(p) => p.children.push(n),
                    None => root = Some(n),
                }
            }
            PROP => {
                let len = be32(b, pos)? as usize;
                let nameoff = be32(b, pos + 4)? as usize;
                pos += 8;
                let v = b.get(pos..pos + len).ok_or("truncated property")?.to_vec();
                pos = (pos + len).div_ceil(4) * 4;
                let name = cstr(strs + nameoff);
                stack.last_mut().ok_or("property outside a node")?.props.push((name, v));
            }
            NOP => {}
            END => break,
            t => return Err(format!("bad device tree token {t}")),
        }
    }
    root.ok_or_else(|| "empty device tree".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_tree() {
        let info = MachineInfo {
            ram_base: 0x8000_0000,
            ram_size: 128 << 20,
            timebase: 10_000_000,
            bootargs: "console=ttyS0".into(),
            has_disk: true,
        };
        let blob = machine_dtb(&info);
        assert_eq!(blob.len() % 4, 0);
        let root = parse(&blob).unwrap();
        assert_eq!(root.prop_u32("#address-cells"), Some(2));
        assert_eq!(root.find("/chosen").unwrap().prop_str("bootargs").unwrap(), "console=ttyS0");
        let mem = root.find("/memory@80000000").unwrap();
        assert_eq!(mem.prop("reg").unwrap(), &[0, 0, 0, 0, 0x80, 0, 0, 0, 0, 0, 0, 0, 0x08, 0, 0, 0][..]);
        let cpu = root.find("/cpus/cpu@0").unwrap();
        assert_eq!(cpu.prop_str("mmu-type").unwrap(), "riscv,sv39");
        assert_eq!(root.find("/cpus").unwrap().prop_u32("timebase-frequency"), Some(10_000_000));
        assert!(root.find("/soc/virtio_mmio@10001000").is_some());
        assert_eq!(root.find("/soc/serial").unwrap().prop_u32("interrupts"), Some(10));
        let mut text = String::new();
        root.to_text(0, &mut text);
        assert!(text.contains("compatible = \"ns16550a\";"));
        let no_disk = parse(&machine_dtb(&MachineInfo { has_disk: false, ..info })).unwrap();
        assert!(no_disk.find("/soc/virtio_mmio").is_none());
    }
}
