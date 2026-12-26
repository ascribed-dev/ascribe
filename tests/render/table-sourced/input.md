| name | help |
| --- | --- |
| script | Runs \<script>alert(1)\</script> on load. |
| onerror | An \<img src=x onerror=alert(1)> image, and *\<b>bold\</b>* text. |
| javascript | A script link, and another. |
| data | A data link and a picture. |
| web | Goes to [the site](https://example.com/keys), [mail](mailto:keys@example.com), and <https://example.com/>. |
| project | See [Rotate keys](/guide/keys/#rotate-keys), [the top](/#options), and the notes (`guide.md`). |
| plain | Writes `<code>` as code, and *emphasis*. |
| www.a.com/&lt;img src=x onerror=alert(4)> | www.a.com/&lt;img src=x onerror=alert(5)> |
| https://a.com/\`&lt;img src=x onerror=alert(6)>\` | https://a.com/<!-- -->`<img src=x onerror=alert(7)>` |
| x@a.com&lt;b> | www.a.com/*&lt;b>bold&lt;/b>* and [a@b.com](mailto:a@b.com) |
| www.a.com/&lt;img src=x onerror=alert(10)> | www.a.com/&lt;img src=x onerror=alert(11)> and www.b.com/<!-- -->`<img src=x onerror=alert(12)>` |

| name | help |
| --- | --- |
| script | Runs <script>alert(1)</script> on load. |
| onerror | An <img src=x onerror=alert(1)> image, and *<b>bold</b>* text. |
| javascript | A [script link](<javascript:alert(1)>). |
