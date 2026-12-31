# Diagrams

```mermaid
graph TD
    A[Christmas] -->|Get money| B(Go shopping)
    B --> C{Let me think}
    C -->|One| D[Laptop]
    C -->|Two| E[Phone]
    style A fill:#ffe08a,stroke:#333
```

```mermaid
sequenceDiagram
    participant Duck
    participant Pond
    Duck->>Pond: Splash
    Note over Duck,Pond: a <br/> b
    Pond-->>Duck: Ripples
```

This one has a remote address and waits for permission:

```mermaid
graph LR
    A --> B
    click A "https://example.com/" _blank
```

This one is broken on purpose:

```mermaid
graph TD
    A[Unclosed --> B
```
