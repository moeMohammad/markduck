interface Named {
  name: string;
  folder: string;
}

const split = (path: string) => path.split(/[\\/]+/).filter(Boolean);

/** Tab labels: the file name, with as many parent folders as it takes to tell same names apart. */
export function labels(files: Named[]): { name: string; folder: string }[] {
  return files.map((file, i) => {
    const twins = files.filter((other, j) => j !== i && other.name === file.name);
    if (!twins.length) return { name: file.name, folder: "" };
    const parts = split(file.folder);
    let depth = 1;
    const tail = (path: string[]) => path.slice(-depth).join("/");
    while (depth < parts.length && twins.some((twin) => tail(split(twin.folder)) === tail(parts))) depth++;
    return { name: file.name, folder: tail(parts) };
  });
}
