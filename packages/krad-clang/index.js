import { defineComponent } from "../krad-utils/index.js";

export const component = defineComponent({
  name: "krad-clang",
  source: {
    directory: "cheerp-compiler",
    focus: ["llvm/include/llvm/Cheerp", "llvm/lib/CheerpUtils", "llvm/lib/CheerpWriter", "clang/test/Cheerp"],
    license: "Apache-2.0 WITH LLVM-exception",
    licenseFile: "LICENSE.TXT",
    repository: "https://github.com/leaningtech/cheerp-compiler",
    revision: "0596bd128750d43569d17d56e443a95066d3461f",
  },
});
