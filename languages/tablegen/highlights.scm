(comment) @comment
(multiline_comment) @comment
(string_string) @string
(code_string) @string.special
(number) @number
(preprocessor) @preproc

[
  "class"
  "def"
  "defm"
  "multiclass"
  "let"
  "foreach"
  "if"
  "then"
  "else"
  "in"
  "include"
] @keyword

(class
  name: (identifier) @type)

(multiclass
  (identifier) @type)

(parent_class_list
  (identifier) @type)

(template_arg
  (identifier) @variable.parameter)

(let_item
  (identifier) @variable)

(instruction
  (identifier) @property)

(value
  (identifier) @variable)
