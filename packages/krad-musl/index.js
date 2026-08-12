import { defineComponent } from "../krad-utils/index.js";

export const component = defineComponent({
  name: "krad-musl",
  dependencies: ["krad-clang", "krad-utils"],
  source: {
    directory: "cheerp-musl",
    focus: ["arch", "include", "src", "tools"],
    license: "MIT",
    licenseFile: "COPYRIGHT",
    repository: "https://github.com/leaningtech/cheerp-musl",
    revision: "dd07ec8e7c52f8dc4351bf9b329df3b1d190470a",
  },
});
