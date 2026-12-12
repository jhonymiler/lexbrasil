-- LexBrasil: artefato gerado deterministicamente a partir da IR e do cenário. Não editar.
-- achado: fd_64c5bb27935d139ab955
-- statement_sha256: 8f27d693ba1a6ff0e7c640871ddd89eb881c46cb4cf20579e913c648d8358a15
theorem compliance_impossible
    (f_belongs_x f_belongs_y f_exception d__company__disclose__data : Prop)
    (ctx_belongs_x : f_belongs_x)
    (ctx_belongs_y : f_belongs_y)
    (ctx_exception : ¬ f_exception)
    (rule_synthetic_b : f_belongs_y → ¬ d__company__disclose__data)
    (rule_synthetic_a : (f_belongs_x ∧ ¬ f_exception) → d__company__disclose__data) :
    False := by
  first
  | (simp_all; done)
  | omega

#print axioms compliance_impossible
