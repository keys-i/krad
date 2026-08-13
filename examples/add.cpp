extern "C" {
[[cheerp::jsexport, cheerp::wasm]] int krad_add(int left, int right) {
  return left + right;
}
}
