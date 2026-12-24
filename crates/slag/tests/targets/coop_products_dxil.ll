target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.ByteAddressBuffer = type { i32 }
%struct.RWByteAddressBuffer = type { i32 }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.ResRet.f16 = type { half, half, half, half, i32 }
%dx.types.LinAlgMatrixC8M6N8U0S0 = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.LinAlgMatrixC21M6N8U0S0 = type { i8* }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }
%dx.types.LinAlgMatrixC19M6N7U0S0 = type { i8* }
%dx.types.LinAlgMatrixC8M6N8U2S0 = type { i8* }

@table = internal unnamed_addr constant [3 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00], align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC8M6N8U0S0 @dx.op.linAlgMatrixLoadFromDescriptor.mC8M6N8U0S0(i32, %dx.types.Handle, i32, i32, i32, i32) #2

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare <6 x half> @dx.op.linAlgConvert.v6f16.v6f32(i32, <6 x float>, i32, i32) #2

; Function Attrs: nounwind
declare <6 x half> @dx.op.linAlgMatVecMulAdd.v6f16.mC8M6N8U0S0.v8f16.v6f16(i32, %dx.types.LinAlgMatrixC8M6N8U0S0, i1, <8 x half>, i32, <6 x half>) #2

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC21M6N8U0S0 @dx.op.linAlgMatrixLoadFromDescriptor.mC21M6N8U0S0(i32, %dx.types.Handle, i32, i32, i32, i32) #2

; Function Attrs: nounwind
declare <2 x i32> @dx.op.linAlgConvert.v2i32.v8f16(i32, <8 x half>, i32, i32) #2

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare <8 x float> @dx.op.linAlgConvert.v8f32.v2i32(i32, <2 x i32>, i32, i32) #2

; Function Attrs: nounwind
declare <6 x float> @dx.op.linAlgMatVecMulAdd.v6f32.mC21M6N8U0S0.v2i32.v6f32(i32, %dx.types.LinAlgMatrixC21M6N8U0S0, i1, <2 x i32>, i32, <6 x float>) #2

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC19M6N7U0S0 @dx.op.linAlgMatrixLoadFromDescriptor.mC19M6N7U0S0(i32, %dx.types.Handle, i32, i32, i32, i32) #2

; Function Attrs: nounwind
declare <6 x i32> @dx.op.linAlgMatVecMul.v6i32.mC19M6N7U0S0.v2i32(i32, %dx.types.LinAlgMatrixC19M6N7U0S0, i1, <2 x i32>, i32) #2

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC8M6N8U2S0 @dx.op.linAlgMatrixOuterProduct.mC8M6N8U2S0.v6f16.v8f16(i32, i1, <6 x half>, <8 x half>) #2

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixAccumulateToDescriptor.mC8M6N8U2S0(i32, %dx.types.LinAlgMatrixC8M6N8U2S0, %dx.types.Handle, i32, i32, i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.linAlgVectorAccumulateToDescriptor.v6f32(i32, %dx.types.Handle, i32, i32, <6 x float>) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

define void @run() {
  %1 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 0 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %1, %dx.types.ResourceProperties { i32 11, i32 0 })  ; AnnotateHandle(res,props)
  %3 = alloca [2 x float], align 4
  %4 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 1 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %5 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %4, %dx.types.ResourceProperties { i32 4107, i32 0 })  ; AnnotateHandle(res,props)
  %6 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %7 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 0, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %8 = extractvalue %dx.types.ResRet.f16 %7, 0
  %9 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 2, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %10 = extractvalue %dx.types.ResRet.f16 %9, 0
  %11 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 4, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %12 = extractvalue %dx.types.ResRet.f16 %11, 0
  %13 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 6, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %14 = extractvalue %dx.types.ResRet.f16 %13, 0
  %15 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 8, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %16 = extractvalue %dx.types.ResRet.f16 %15, 0
  %17 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 10, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %18 = extractvalue %dx.types.ResRet.f16 %17, 0
  %19 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 12, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %20 = extractvalue %dx.types.ResRet.f16 %19, 0
  %21 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %2, i32 14, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %22 = extractvalue %dx.types.ResRet.f16 %21, 0
  %23 = call %dx.types.LinAlgMatrixC8M6N8U0S0 @dx.op.linAlgMatrixLoadFromDescriptor.mC8M6N8U0S0(i32 325, %dx.types.Handle %2, i32 128, i32 0, i32 2, i32 128)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  %24 = insertelement <8 x half> zeroinitializer, half %8, i32 0
  %25 = insertelement <8 x half> %24, half %10, i32 1
  %26 = insertelement <8 x half> %25, half %12, i32 2
  %27 = insertelement <8 x half> %26, half %14, i32 3
  %28 = insertelement <8 x half> %27, half %16, i32 4
  %29 = insertelement <8 x half> %28, half %18, i32 5
  %30 = insertelement <8 x half> %29, half %20, i32 6
  %31 = insertelement <8 x half> %30, half %22, i32 7
  %32 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %2, i32 1024, i32 undef, i8 15, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %33 = extractvalue %dx.types.ResRet.f32 %32, 0
  %34 = extractvalue %dx.types.ResRet.f32 %32, 1
  %35 = extractvalue %dx.types.ResRet.f32 %32, 2
  %36 = extractvalue %dx.types.ResRet.f32 %32, 3
  %37 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %2, i32 1040, i32 undef, i8 3, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %38 = extractvalue %dx.types.ResRet.f32 %37, 0
  %39 = extractvalue %dx.types.ResRet.f32 %37, 1
  %40 = insertelement <6 x float> zeroinitializer, float %33, i32 0
  %41 = insertelement <6 x float> %40, float %34, i32 1
  %42 = insertelement <6 x float> %41, float %35, i32 2
  %43 = insertelement <6 x float> %42, float %36, i32 3
  %44 = insertelement <6 x float> %43, float %38, i32 4
  %45 = insertelement <6 x float> %44, float %39, i32 5
  %46 = call <6 x half> @dx.op.linAlgConvert.v6f16.v6f32(i32 341, <6 x float> %45, i32 9, i32 8)  ; LinAlgConvert(inputVector,inputInterpretation,outputInterpretation)
  %47 = call <6 x half> @dx.op.linAlgMatVecMulAdd.v6f16.mC8M6N8U0S0.v8f16.v6f16(i32 337, %dx.types.LinAlgMatrixC8M6N8U0S0 %23, i1 true, <8 x half> %31, i32 8, <6 x half> %46)  ; LinAlgMatVecMulAdd(matrix,isOutputSigned,inputVector,inputInterpretation,biasVector)
  %48 = extractelement <6 x half> %47, i32 0
  %49 = extractelement <6 x half> %47, i32 1
  %50 = extractelement <6 x half> %47, i32 2
  %51 = extractelement <6 x half> %47, i32 3
  %52 = extractelement <6 x half> %47, i32 4
  %53 = extractelement <6 x half> %47, i32 5
  %54 = call %dx.types.LinAlgMatrixC21M6N8U0S0 @dx.op.linAlgMatrixLoadFromDescriptor.mC21M6N8U0S0(i32 325, %dx.types.Handle %2, i32 256, i32 0, i32 3, i32 128)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  %55 = call <2 x i32> @dx.op.linAlgConvert.v2i32.v8f16(i32 341, <8 x half> %31, i32 8, i32 21)  ; LinAlgConvert(inputVector,inputInterpretation,outputInterpretation)
  %56 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %2, i32 1088, i32 undef, i8 3, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %57 = extractvalue %dx.types.ResRet.i32 %56, 0
  %58 = extractvalue %dx.types.ResRet.i32 %56, 1
  %59 = insertelement <2 x i32> zeroinitializer, i32 %57, i32 0
  %60 = insertelement <2 x i32> %59, i32 %58, i32 1
  %61 = call <8 x float> @dx.op.linAlgConvert.v8f32.v2i32(i32 341, <2 x i32> %60, i32 21, i32 9)  ; LinAlgConvert(inputVector,inputInterpretation,outputInterpretation)
  %62 = extractelement <8 x float> %61, i32 0
  %63 = extractelement <8 x float> %61, i32 1
  %64 = extractelement <8 x float> %61, i32 2
  %65 = extractelement <8 x float> %61, i32 3
  %66 = extractelement <8 x float> %61, i32 4
  %67 = extractelement <8 x float> %61, i32 5
  %68 = insertelement <6 x float> zeroinitializer, float %62, i32 0
  %69 = insertelement <6 x float> %68, float %63, i32 1
  %70 = insertelement <6 x float> %69, float %64, i32 2
  %71 = insertelement <6 x float> %70, float %65, i32 3
  %72 = insertelement <6 x float> %71, float %66, i32 4
  %73 = insertelement <6 x float> %72, float %67, i32 5
  %74 = call <6 x float> @dx.op.linAlgMatVecMulAdd.v6f32.mC21M6N8U0S0.v2i32.v6f32(i32 337, %dx.types.LinAlgMatrixC21M6N8U0S0 %54, i1 true, <2 x i32> %55, i32 21, <6 x float> %73)  ; LinAlgMatVecMulAdd(matrix,isOutputSigned,inputVector,inputInterpretation,biasVector)
  %75 = extractelement <6 x float> %74, i32 0
  %76 = extractelement <6 x float> %74, i32 1
  %77 = extractelement <6 x float> %74, i32 2
  %78 = extractelement <6 x float> %74, i32 3
  %79 = extractelement <6 x float> %74, i32 4
  %80 = extractelement <6 x float> %74, i32 5
  %81 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %2, i32 16, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %82 = extractvalue %dx.types.ResRet.i32 %81, 0
  %83 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %2, i32 20, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %84 = extractvalue %dx.types.ResRet.i32 %83, 0
  %85 = call %dx.types.LinAlgMatrixC19M6N7U0S0 @dx.op.linAlgMatrixLoadFromDescriptor.mC19M6N7U0S0(i32 325, %dx.types.Handle %2, i32 384, i32 8, i32 1, i32 128)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  %86 = insertelement <2 x i32> zeroinitializer, i32 %82, i32 0
  %87 = insertelement <2 x i32> %86, i32 %84, i32 1
  %88 = call <6 x i32> @dx.op.linAlgMatVecMul.v6i32.mC19M6N7U0S0.v2i32(i32 336, %dx.types.LinAlgMatrixC19M6N7U0S0 %85, i1 true, <2 x i32> %87, i32 19)  ; LinAlgMatVecMul(matrix,isOutputSigned,inputVector,interpretation)
  %89 = extractelement <6 x i32> %88, i32 0
  %90 = extractelement <6 x i32> %88, i32 1
  %91 = extractelement <6 x i32> %88, i32 2
  %92 = extractelement <6 x i32> %88, i32 3
  %93 = extractelement <6 x i32> %88, i32 4
  %94 = extractelement <6 x i32> %88, i32 5
  %95 = getelementptr [2 x float], [2 x float]* %3, i32 0, i32 0
  store float 0.000000e+00, float* %95, align 4
  %96 = getelementptr [2 x float], [2 x float]* %3, i32 0, i32 1
  store float 0.000000e+00, float* %96, align 4
  br label %97

; <label>:97                                      ; preds = %132, %0
  %98 = phi i32 [ 0, %0 ], [ %133, %132 ]
  %99 = icmp slt i32 %98, 3
  br i1 %99, label %126, label %100

; <label>:100                                     ; preds = %97
  %101 = load float, float* %95, align 4
  %102 = load float, float* %96, align 4
  %103 = insertelement <6 x half> zeroinitializer, half %48, i32 0
  %104 = insertelement <6 x half> %103, half %49, i32 1
  %105 = insertelement <6 x half> %104, half %50, i32 2
  %106 = insertelement <6 x half> %105, half %51, i32 3
  %107 = insertelement <6 x half> %106, half %52, i32 4
  %108 = insertelement <6 x half> %107, half %53, i32 5
  %109 = call %dx.types.LinAlgMatrixC8M6N8U2S0 @dx.op.linAlgMatrixOuterProduct.mC8M6N8U2S0.v6f16.v8f16(i32 340, i1 true, <6 x half> %108, <8 x half> %31)  ; LinAlgMatrixOuterProduct(isInputSigned,vectorA,vectorB)
  call void @dx.op.linAlgMatrixAccumulateToDescriptor.mC8M6N8U2S0(i32 338, %dx.types.LinAlgMatrixC8M6N8U2S0 %109, %dx.types.Handle %5, i32 256, i32 0, i32 4, i32 128)  ; LinAlgMatrixAccumulateToDescriptor(matrix,handle,offset,stride,layout,align)
  %110 = insertelement <6 x float> zeroinitializer, float %75, i32 0
  %111 = insertelement <6 x float> %110, float %76, i32 1
  %112 = insertelement <6 x float> %111, float %77, i32 2
  %113 = insertelement <6 x float> %112, float %78, i32 3
  %114 = insertelement <6 x float> %113, float %79, i32 4
  %115 = insertelement <6 x float> %114, float %80, i32 5
  call void @dx.op.linAlgVectorAccumulateToDescriptor.v6f32(i32 342, %dx.types.Handle %5, i32 1024, i32 64, <6 x float> %115)  ; LinAlgVectorAccumulateToDescriptor(handle,offset,align,vector)
  %116 = mul i32 24, %6
  %117 = add i32 2048, %116
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %5, i32 %117, i32 undef, i32 %89, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %118 = add i32 %117, 4
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %5, i32 %118, i32 undef, i32 %90, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %119 = add i32 %117, 8
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %5, i32 %119, i32 undef, i32 %91, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %120 = add i32 %117, 12
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %5, i32 %120, i32 undef, i32 %92, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %121 = add i32 %117, 16
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %5, i32 %121, i32 undef, i32 %93, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %122 = add i32 %117, 20
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %5, i32 %122, i32 undef, i32 %94, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %123 = mul i32 8, %6
  %124 = add i32 4096, %123
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %5, i32 %124, i32 undef, float %101, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %125 = add i32 %124, 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %5, i32 %125, i32 undef, float %102, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void

; <label>:126                                     ; preds = %97
  %127 = getelementptr [3 x float], [3 x float]* @table, i32 0, i32 %98
  %128 = load float, float* %127, align 4
  br label %129

; <label>:129                                     ; preds = %134, %126
  %130 = phi i32 [ 0, %126 ], [ %145, %134 ]
  %131 = icmp slt i32 %130, 2
  br i1 %131, label %134, label %132

; <label>:132                                     ; preds = %129
  %133 = add i32 %98, 1
  br label %97

; <label>:134                                     ; preds = %129
  %135 = mul i32 %130, 12
  %136 = mul i32 %98, 4
  %137 = add i32 %135, %136
  %138 = add i32 512, %137
  %139 = getelementptr [2 x float], [2 x float]* %3, i32 0, i32 %130
  %140 = load float, float* %139, align 4
  %141 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %2, i32 %138, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %142 = extractvalue %dx.types.ResRet.f32 %141, 0
  %143 = fmul fast float %142, %128
  %144 = fadd fast float %140, %143
  store float %144, float* %139, align 4
  %145 = add i32 %130, 1
  br label %129
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!dx.targetTypes = !{!0, !1, !2, !3}
!llvm.ident = !{!4}
!dx.version = !{!5}
!dx.valver = !{!5}
!dx.shaderModel = !{!6}
!dx.resources = !{!7}
!dx.entryPoints = !{!12}

!0 = !{%dx.types.LinAlgMatrixC8M6N8U0S0 undef, i32 8, i32 6, i32 8, i32 0, i32 0}
!1 = !{%dx.types.LinAlgMatrixC21M6N8U0S0 undef, i32 21, i32 6, i32 8, i32 0, i32 0}
!2 = !{%dx.types.LinAlgMatrixC19M6N7U0S0 undef, i32 19, i32 6, i32 7, i32 0, i32 0}
!3 = !{%dx.types.LinAlgMatrixC8M6N8U2S0 undef, i32 8, i32 6, i32 8, i32 2, i32 0}
!4 = !{!"slag"}
!5 = !{i32 1, i32 10}
!6 = !{!"cs", i32 6, i32 10}
!7 = !{!8, !10, null, null}
!8 = !{!9}
!9 = !{i32 0, %struct.ByteAddressBuffer* undef, !"weights", i32 0, i32 0, i32 1, i32 11, i32 0, null}
!10 = !{!11}
!11 = !{i32 0, %struct.RWByteAddressBuffer* undef, !"gradients", i32 0, i32 0, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!12 = !{void ()* @run, !"run", null, !7, !13}
!13 = !{i32 0, i64 2207621578800, i32 4, !14}
!14 = !{i32 4, i32 1, i32 1}
