# Code in many languages

```bash
#!/usr/bin/env bash
set -euo pipefail
for file in "$HOME"/*.md; do
  echo "Found ${file##*/}" && grep -c --color=never '^#' "$file" # count
done
```

```console
$ npm install --save-dev vite
```

```rust
use std::collections::HashMap;

/// A duck.
#[derive(Debug, Clone)]
pub struct Duck<'a> {
    name: &'a str,
    age: u32,
}

impl<'a> Duck<'a> {
    pub const LEGS: usize = 2;
    pub fn quack(&self, times: usize) -> Option<String> {
        if times == 0 { return None; }
        Some(format!("{}\n", self.name).repeat(times))
    }
}
```

```typescript
import { readFile } from "node:fs/promises";

@sealed
export class Duck extends Bird implements Quacks {
  constructor(private readonly name: string, public age = 0x2a) { super(); }
  async quack(times: number): Promise<string | null> {
    return times > 0 && this.name ? `${this.name}: ${"quack ".repeat(times)}` : null;
  }
}
```

```jsx
const App = ({ name }) => <Duck className="wet" name={name} onClick={() => quack(1)}>Hi</Duck>;
```

```python
from dataclasses import dataclass

@dataclass(frozen=True)
class Duck:
    """A duck."""
    name: str = "Donald"

    def quack(self, times: int = 1) -> str:
        return f"{self.name}: {'quack' * times!r}" if times else None  # maybe
```

```json
{ "name": "duck", "legs": 2, "wet": true, "eggs": null, "tags": ["a\n"] }
```

```yaml
name: duck
legs: 2
wet: true # always
tags: ["a", b]
```

```toml
[package]
name = "duck"
legs = 2
wet = true
```

```diff
diff --git a/a.md b/a.md
@@ -1,2 +1,2 @@
-old line
+new line
 same
```

```html
<!DOCTYPE html>
<a class="duck" href="#x">Quack &amp; run</a> <!-- comment -->
<script>alert("only text");</script>
```

```css
@media (min-width: 40em) {
  .duck:hover > #pond { color: #f2b705; margin: 0 1.5rem; --x: var(--y, "a"); }
}
```

```c
#include <stdio.h>
#define LEGS 2
int main(void) { printf("%d\n", LEGS); return 0; }
```

```go
package main

import "fmt"

func (d *Duck) Quack(n int) error {
	fmt.Printf("%s %d\n", d.Name, n)
	return nil
}
```

```java
@Override
public final class Duck<T extends Bird> { private static final int LEGS = 2; }
```

```sql
SELECT name, COUNT(*) FROM ducks WHERE legs = 2 AND name LIKE 'D%' GROUP BY name; -- all
```

```dockerfile
FROM rust:1.90 AS build
RUN cargo build --release
```

```makefile
build: main.c
	$(CC) -o $@ $<
```

```php
<?php echo "Hello $name", strtoupper('x'); ?>
```

```ruby
class Duck < Bird
  def quack(n) = puts "#{@name} #{n}" # loud
end
```

```powershell
Get-ChildItem -Path $HOME | Where-Object { $_.Length -gt 1kb }
```
