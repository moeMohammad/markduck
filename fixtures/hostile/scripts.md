# Scripts <script>alert(1)</script>

<script>alert(1)</script>

<SCRIPT SRC=https://evil.example/x.js></SCRIPT>

<script type="text/javascript">

document.write("<img src=x onerror=alert(1)>");

</script>

Inline <script>alert(2)</script> and <scr<script>ipt>alert(3)</script>.

<script
src="https://evil.example/x.js"
>

<style>@import "https://evil.example/x.css"; body { display: none }</style>

<link rel="stylesheet" href="https://evil.example/x.css">
<meta http-equiv="refresh" content="0; url=https://evil.example/">
<base href="https://evil.example/">

<noscript><img src=x onerror=alert(1)></noscript>
<template><script>alert(1)</script></template>

`<script>alert(4)</script>`

```html
<script>alert(5)</script>
```

<!-- <script>alert(6)</script> --> <!--><script>alert(7)</script>-->

<![CDATA[<script>alert(8)</script>]]>

<?php echo "<script>alert(9)</script>"; ?>

The end is still readable.
