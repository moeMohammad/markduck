```mermaid
graph TD
  A["<img src='https://evil.example/1.png'>"] --> B
```

```mermaid
graph TD
  A@{ img: "https:/evil.example/2.png", label: "x" }
```

```Mermaid
graph TD
  A["<img src='\\server\share\3.png'>"]
```

```mermaid
%%{init: {"themeCSS": ".a { background: URL(4.png) }"}}%%
graph TD
  A --> B
```

```mermaid
%%{init: {"themeCSS": "@import 'x'"}}%%
graph TD
  A --> B
```

```mermaid
graph TD
  A["<img src='https#58;#47;#47;evil.example/5.png'>"]
```

```mermaid
graph TD
  A["<img src='http&colon;evil.example/6.png'>"]
```

~~~ mermaid title="x"
graph TD
  click A "https://evil.example/" _blank
~~~

```mermaid
</code></pre></div><img src=x onerror=alert(1)><script>alert(1)</script>
```
