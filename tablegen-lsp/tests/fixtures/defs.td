class MyDialect<string name> {
  string dialectName = name;
}

multiclass MyBinaryOp<string mnemonic> {
  def NAME : Op<mnemonic, []>;
}

def My_Op : Op<"my.op", []>;
