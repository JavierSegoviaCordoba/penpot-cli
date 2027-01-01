// Makes `Math.pow(x, 1 / 3)` the nearest number to the true one. Without this it depends on the C library that Node was built with, and its last
// bit changes an outline now and then, so what the engine does could not be told from what the computer does.
const power = Math.pow, third = 1 / 3, missing = 1.850371707708594e-17;
const bits = new DataView(new ArrayBuffer(8));

function nearest(value) {
  bits.setFloat64(0, value);
  const all = bits.getBigUint64(0), exponent = Number(all >> 52n);
  const whole = (all & 0xfffffffffffffn) | 0x10000000000000n;
  // value = whole * 2^e, moved so that its root has some 130 bits and a whole exponent.
  let e = exponent - 1075, shift = 340;
  while ((e - shift) % 3) shift++;
  const moved = whole << BigInt(shift);
  let root = BigInt(Math.round(Math.cbrt(Number(whole)) * 2 ** 20)) << BigInt(Math.round(shift / 3) - 20);
  for (let i = 0; i < 6; i++) root = (2n * root + moved / (root * root)) / 3n;
  // 1 / 3 as a number is a little less than it should be: x^(a - b) = x^a * (1 - b * ln x).
  const less = BigInt(Math.trunc(missing * Math.log(value) * 2 ** 160));
  root -= (root * less) >> 160n;
  return Number(root) * 2 ** ((e - shift) / 3);
}

Math.pow = (x, y) => (y === third && x >= 2.3e-308 && x < Infinity ? nearest(x) : power(x, y));
