include "mlir/IR/OpBase.td"

// Basic TableGen fixture for Zed highlighting.

class MyDialect<string name> {
  string dialectName = name;
}

multiclass MyBinaryOp<string mnemonic> {
  def NAME : Op<mnemonic, []>;
}

let summary = "Example op" in {
  def My_Op : Op<"my.op", []>;
}
