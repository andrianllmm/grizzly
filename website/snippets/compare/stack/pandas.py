(pd.concat([q1, q2, q3])
  .drop_duplicates("customer_id")
  [["customer_id"]])
