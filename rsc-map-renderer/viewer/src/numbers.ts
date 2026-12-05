/** Every number the apps write, in English whatever the browser's language: commas between thousands, "4,467,939". */
const EN = new Intl.NumberFormat("en");

/** A number with commas between its thousands, its fraction kept to three places: "4,467,939", "1,234.5". */
export function thousands(n: number): string {
    return EN.format(n);
}

/** A whole number with commas between its thousands, any fraction dropped: "4,467,939". */
export function wholeThousands(n: number): string {
    return EN.format(Math.trunc(n));
}
