#let youtube(url) = html.elem("div", attrs: (
  data-blog-provider: "youtube",
  data-blog-url: url,
))

#let tweet(url) = html.elem("div", attrs: (
  data-blog-provider: "tweet",
  data-blog-url: url,
))

#let niconico(url) = html.elem("div", attrs: (
  data-blog-provider: "niconico",
  data-blog-url: url,
))

#let iframe(url) = html.elem("div", attrs: (
  data-blog-provider: "iframe",
  data-blog-url: url,
))

#let post(id, label: none) = html.elem(
  "a",
  attrs: if label == none {
    (href: "#post:" + id, data-blog-post: id, data-blog-post-auto: "1")
  } else {
    (href: "#post:" + id, data-blog-post: id)
  },
  if label == none { id } else { label },
)
