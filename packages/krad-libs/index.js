import { defineComponent } from "../krad-utils/index.js";

export const component = defineComponent({
  name: "krad-libs",
  dependencies: ["krad-clang", "krad-utils", "krad-musl"],
  source: {
    directory: "cheerp-libs",
    focus: ["system", "stdlibs", "wasm"],
    license: "Apache-2.0 WITH LLVM-exception",
    licenseFile: "LICENSE.TXT",
    repository: "https://github.com/leaningtech/cheerp-libs",
    revision: "a578cfaa28bde51f1ae8b17980e6bf7727333be7",
  },
});
