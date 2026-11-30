(orders
  .merge(customers, on="customer_id",
         how="left")
  [["order_id", "name", "amount"]])
