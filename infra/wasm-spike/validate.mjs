// T-301: prototipe ekstensi WebAssembly (validator aturan), dijalankan Node.
//
// Modul ini dirakit byte-per-byte supaya prototipe dapat diuji tanpa build,
// tanpa toolchain wasm, dan tanpa dependensi. Modul tidak mengimpor apa pun
// (tanpa SQL/berkas/jaringan) dan memorinya dibatasi satu halaman 64 KiB.
// Ini prototipe inti WebAssembly; embedding Wasmtime + Component Model
// (fuel, epoch, WIT) masih rencana di laporan kelayakan.

const MAGIC = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
const encoder = new TextEncoder();

function u32(value) {
  const out = [];
  do {
    let byte = value & 0x7f;
    value >>>= 7;
    if (value !== 0) byte |= 0x80;
    out.push(byte);
  } while (value !== 0);
  return out;
}

function section(id, payload) {
  return [id, ...u32(payload.length), ...payload];
}

function name(value) {
  const bytes = [...encoder.encode(value)];
  return [...u32(bytes.length), ...bytes];
}

function buildValidator() {
  // (func (param i32 i32) (result i32)): amount >= 1 && maxPercent in 1..=100.
  const type = section(1, [0x01, 0x60, 0x02, 0x7f, 0x7f, 0x01, 0x7f]);
  const funcs = section(3, [0x01, 0x00]);
  const memory = section(5, [0x01, 0x01, 0x01, 0x01]); // min 1, max 1 halaman
  const exports = section(7, [
    0x02,
    ...name("validate"),
    0x00,
    0x00,
    ...name("memory"),
    0x02,
    0x00,
  ]);
  const body = [
    0x00, // tanpa lokal
    0x20, 0x00, 0x41, 0x01, 0x4e, // amount >= 1
    0x20, 0x01, 0x41, 0x01, 0x4e, // max >= 1
    0x71, // and
    0x20, 0x01, 0x41, 0xE4, 0x00, 0x4c, // max <= 100
    0x71, // and
    0x0b, // end
  ];
  const code = section(10, [0x01, ...u32(body.length), ...body]);
  return Uint8Array.from([...MAGIC, ...type, ...funcs, ...memory, ...exports, ...code]);
}

function instantiate() {
  const module = new WebAssembly.Module(buildValidator());
  const instance = new WebAssembly.Instance(module, {});
  return { module, instance };
}

function check() {
  const { module, instance } = instantiate();
  const validate = instance.exports.validate;
  const memory = instance.exports.memory;

  const cases = [
    [1000, 10, 1],
    [1, 1, 1],
    [1000, 100, 1],
    [0, 10, 0],
    [-5, 10, 0],
    [1000, 0, 0],
    [1000, 101, 0],
  ];
  for (const [amount, percent, expected] of cases) {
    const actual = validate(amount, percent);
    if (actual !== expected) {
      throw new Error(
        `validate(${amount}, ${percent}) = ${actual}, harus ${expected}`,
      );
    }
  }

  const imports = WebAssembly.Module.imports(module);
  if (imports.length !== 0) {
    throw new Error(`modul tidak boleh mengimpor host: ${JSON.stringify(imports)}`);
  }
  if (memory.buffer.byteLength !== 65536) {
    throw new Error(`memori awal ${memory.buffer.byteLength}, harus 65536`);
  }
  let growBlocked = false;
  try {
    const grown = memory.grow(1);
    growBlocked = grown === -1;
  } catch (error) {
    growBlocked = error instanceof RangeError;
  }
  if (!growBlocked) {
    throw new Error("memori masih dapat tumbuh melewati batas");
  }

  console.log(
    JSON.stringify({
      wasm_bytes: buildValidator().length,
      memory_bytes: memory.buffer.byteLength,
      imports: imports.length,
      cases: cases.length,
      status: "PASS",
    }),
  );
}

check();
